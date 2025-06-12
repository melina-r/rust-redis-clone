use crate::commands::errors::CommandError;
use crate::commands::cluster_commands::cluster::*;
use crate::node::redis_node::Node;
use channels::channel_controller::ChannelController;
use std::sync::mpsc::{channel, Receiver, Sender};
use server::config::config_struct::{Config, ConfigParameter};
use server::logs::logger::Logger;
use core::str;
use std::net::Ipv4Addr;
use protocol::parser::Parser;
use protocol::resp_value::RespValue;
use protocol::serializer::Serializer;
use server::commands::channels::channel::{publish_message, subscribe, unsubscribe};
use std::sync::{Arc, Mutex};
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::MutexGuard,
    thread::{self},
    time::{SystemTime, UNIX_EPOCH},
};

//const SERVER_ADDR: &str = "127.0.0.1:6379";
const ALLOWED_COMMANDS: &str = "lpush rpush lpop rpop lset lindex linsert ltrim llen lmove lrem lrange 
                                sadd scard sdiff sinter sismember smembers smove spop srem sunion
                                append get getdel getrange getset set strlen mget mset incr decr";

pub struct Server {
    listener: TcpListener,
    node: Arc<Mutex<Node>>,
    channel_controller: Arc<Mutex<ChannelController>>,
    log_channel: Sender<Vec<u8>>,
    config: Config
}

impl Server {
    pub fn new(conf_path: &String, replication: Option<&str>) -> Option<Server> {
        let config = match Config::build_config(conf_path.as_str()){
            Ok(config) => config,
            Err(_) => {
                println!("[ERR] Hubo un error al ingresar archivo config.");
                return None;
            },
        };
        let ip = Server::read_ip_value(config.get_for_server("ip".to_string()))?;
        let port = Server::read_usize_value(config.get_for_server("port".to_string()))?;
        let log_file = Server::read_string_value(config.get_for_server("log_file".to_string()))?;
        
        let logger = Logger::new(&log_file)?;
        let log_channel = logger.get_log_channel();

        let listener = match TcpListener::bind((ip, port)) {
            Ok(listener) => {
                Server::log_message(&log_channel, "[LOG] Server conectado. Esperando conexiones...");
                listener
            }
            Err(_) => {
                Server::log_message(&log_channel, "[ERR] Hubo un error al levantar el servidor.");
                return None;
            }
        };

        let channel_controller = Arc::new(Mutex::new(ChannelController::new()));

        let node = match Node::new(
                Server::read_usize_value(config.get_for_server("node_port".to_string()))?,
                Server::read_ip_value(config.get_for_server("node_ip".to_string()))?,
                Server::read_usize_value(config.get_for_server("node_starting_hashlot".to_string()))?,
                Server::read_usize_value(config.get_for_server("node_finishing_hashlot".to_string()))?,
                log_channel.clone()
            ){
            Some(node) => {
                let log = format!("[LOG] Se inició el nodo con ID: {}", node.get_id());
                Server::log_message(&log_channel, &log);
                Arc::new(Mutex::new(node))
            },
            None => {
                Server::log_message(&log_channel, "[ERR] Hubo un error al crear el nodo.");
                return None;
            }
        };

        Some(Server {
            listener,
            node,
            channel_controller,
            log_channel,
            config
        })
    }

    fn read_ip_value(mut values: Vec<ConfigParameter>) -> Option<Ipv4Addr>{
        let value = values.remove(0);
        if let ConfigParameter::ParamIpv4(val) = value{
            return Some(val);
        }
        None
    }

    fn read_usize_value(mut values: Vec<ConfigParameter>) -> Option<u16>{
        let value = values.remove(0);
        if let ConfigParameter::ParamUsize(val) = value{
            return Some(val as u16);
        }
        None
    }

    fn read_string_value(mut values: Vec<ConfigParameter>) -> Option<String>{
        let value = values.remove(0);
        if let ConfigParameter::ParamString(val) = value{
            return Some(val as String);
        }
        None
    }

    fn log_message(logger: &Sender<Vec<u8>>, message: &str) {
        if let Err(err) = logger.send(message.as_bytes().to_vec()) {
            println!("ERROR ENVIANDO AL LOG: {}", err); // TODO: manejar el error del logger
        };
    }

    fn conect_client(&self, stream: TcpStream) {
        Server::log_message(&self.log_channel, "[LOG] Conexion establecida!");
        let logger = self.log_channel.clone();
        self.handle_connection(stream, logger);
    }

    pub fn accept_clients(&self) {
        for stream in self.listener.incoming() {
            match stream {
                Ok(val) => {
                    self.conect_client(val);
                }
                Err(_) => {
                    Server::log_message(&self.log_channel, "[ERR] Hubo un error al aceptar la conexion.");
                    return;
                }
            };
        }
    }

    fn get_data_from_message(items: Vec<RespValue>, stream: &mut TcpStream) -> Option<Vec<String>> {
        let serializer: Serializer = Serializer::new();
        let mut data = Vec::<String>::with_capacity(items.len());
        for v in items {
            match v {
                RespValue::BulkString(Some(s)) => data.push(s),
                _ => {
                    // formato inválido
                    let e = serializer
                        .serialize_error("El Redis Server debe recibir un array de bulk strings");
                    let _ = stream.write_all(&e);
                    return None;
                }
            }
        }
        Some(data)
    }

    fn handle_parser(buffer: &[u8; 1024], stream: &mut TcpStream, logger: &Sender<Vec<u8>>) -> Option<Vec<String>> {
        let mut parser = Parser::new();
        let serializer: Serializer = Serializer::new();
        match parser.parse(buffer) {
            Ok((parse_result, _)) => {
                let msg_parsed = parse_result;

                match msg_parsed {
                    RespValue::Array(Some(items)) => {
                        let data = Server::get_data_from_message(items, stream)?;
                        return Some(data);
                    }
                    _ => {
                        let e = serializer.serialize_error(
                            "El Redis Server debe recibir un array de bulk strings",
                        );
                        let _ = stream.write_all(&e);
                        return None;
                    }
                }
            }
            Err(err) => {
                let err_msg = err.to_string();
                let resp_bytes = serializer.serialize_error(&err_msg);
                send_response(stream, resp_bytes, logger);
            }
        }

        None
    }

    fn handle_commands(stream: &mut TcpStream, logger: &Sender<Vec<u8>>, node: Arc<Mutex<Node>>, log_channel: &Sender<Vec<u8>>) {
        let mut buffer = [0; 1024];
        let mut bytes_read = read_from_stream(stream, &mut buffer, logger);
        while bytes_read != 0 {
            let data = match Server::handle_parser(&buffer, stream, logger) {
                Some(value) => value,
                None => return,
            };

            let log = format!("[LOG] comando recibido: {}", data[0]);
            Server::log_message(log_channel, &log);

            if let Ok(mut node) = node.lock() {
                let response = Server::match_command(&mut node, data, logger);
                node.save_to_file();
                send_response(stream, response, logger);
            }
            bytes_read = read_from_stream(stream, &mut buffer, logger);
        }
    }

    fn handle_channels(
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
        controller: Arc<Mutex<ChannelController>>,
        id: &String,
    ) {
        let mut buffer = [0; 1024];
        let mut bytes_read = read_from_stream(stream, &mut buffer, logger);

        while bytes_read != 0 {
            let data = match Server::handle_parser(&buffer, stream, logger) {
                Some(value) => value,
                None => return,
            };

            if let Ok(ctrl) = controller.lock() {
                let response = Server::match_channel_command(data, ctrl, stream, logger, id);

                if let Some(msg) = response {
                    send_response(stream, msg, logger);
                }
            }
            bytes_read = read_from_stream(stream, &mut buffer, logger);
        }
    }

    fn generate_id() -> String {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{}", timestamp)
    }

    fn handle_connection(&self, mut stream: TcpStream, logger: Sender<Vec<u8>>) {
        let node = Arc::clone(&self.node); // Clonar la referencia compartida
        let controller = self.channel_controller.clone();
        let id = Server::generate_id();

        let log = format!("[LOG] A punto de lanzar el thread del cliente: {}", id);
        Server::log_message(&self.log_channel, &log);

        thread::spawn(move || {
            let mut buffer = [0; 1024];
            let bytes_read = read_from_stream(&stream, &mut buffer, &logger);
            if bytes_read == 0 {
                return;
            }

            match Server::handle_parser(&buffer, &mut stream, &logger) {
                Some(data) => {
                    let comm = match data.first() {
                        Some(value) => value,
                        None => return,
                    };
                    let serializer: Serializer = Serializer::new();
                    match comm.as_str() {
                        "channels" => {
                            let msg: &str = "Interfaz de documentos. Ingrese su comando: ";
                            let response = serializer.serialize_simple_string(msg);
                            send_response(&mut stream, response, &logger);
                            Server::handle_channels(&mut stream, &logger, controller, &id)
                        }
                        "comandos" => {
                            let msg: &str = "Interfaz de comando. Ingrese su comando: ";
                            let response = serializer.serialize_simple_string(msg);
                            send_response(&mut stream, response, &logger);
                            Server::handle_commands(&mut stream, &logger, node, &logger)
                        }
                        _ => {
                            let error: &str = "No ingresó ningún comando válido. Adios!";
                            let response = serializer.serialize_simple_string(error);
                            send_response(&mut stream, response, &logger);
                        }
                    }
                }
                None => return,
            };

            let _ = stream.shutdown(Shutdown::Both);

            let log = format!("Desconectamos al cliente: {}", id);
            Server::log_message(&logger, &log);
        });
    }

    fn match_command(node: &mut Node, mut msg: Vec<String>, logger: &Sender<Vec<u8>>) -> Vec<u8> {
        let serializer = Serializer::new();
        let command = msg.remove(0).to_ascii_lowercase();
        match command.as_str() {
            "ping" => serializer.serialize_simple_string("Pong!"),
            "meet" => {
                let log = format!("[LOG] Meet Command: {}", command);
                Server::log_message(logger, &log);
                match meet(node, msg) {
                    Ok(response) => response,
                    Err(e) => serializer.serialize_error(e.to_string().as_str()),
                }
            },
            "neighbors" => {
                let log = format!("[LOG] Neighbors Command: {}", command);
                Server::log_message(logger, &log);
                match neighbors(node, msg) {
                    Ok(response) => response,
                    Err(e) => serializer.serialize_error(e.to_string().as_str()),
                }
            }
            _ => match ALLOWED_COMMANDS.contains(&command){
                true => match node.execute_command(command, msg){
                    Ok(response) => response,
                    Err(e) => serializer.serialize_error(e.to_string().as_str()),
                },
                false => serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()),
            }
        }
    }

    fn match_channel_command(
        mut msg: Vec<String>,
        controller: MutexGuard<'_, ChannelController>,
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
        id: &String,
    ) -> Option<Vec<u8>> {
        let serializer = Serializer::new();
        let command = msg.remove(0);
        let log = format!("[LOG] Channel Command: {}", command);
        Server::log_message(logger, &log);
        match command.as_str() {
            "ping" => Some(serializer.serialize_simple_string("Pong!")),
            "subscribe" => {
                if subscribe(msg, controller, stream, id).is_err() {
                    return Some(
                        serializer
                            .serialize_error(CommandError::InvalidCommand.to_string().as_str()),
                    );
                };
                None
            }
            "unsubscribe" => {
                if unsubscribe(msg, controller, id).is_err() {
                    return Some(
                        serializer
                            .serialize_error(CommandError::InvalidCommand.to_string().as_str()),
                    );
                };
                None
            }
            "publish" => {
                if publish_message(msg, controller).is_err() {
                    return Some(
                        serializer
                            .serialize_error(CommandError::InvalidCommand.to_string().as_str()),
                    );
                };
                None
            }
            _ => {
                Some(serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()))
            }
        }
    }
}

fn read_from_stream(mut stream: &TcpStream, buffer: &mut [u8; 1024], logger: &Sender<Vec<u8>>) -> usize {
    match stream.read(buffer) {
        Ok(value) => value,
        Err(_) => {
            Server::log_message(logger, "[ERR] Hubo un error al leer del socket.");
            usize::MIN
        }
    }
}

fn send_response(stream: &mut TcpStream, response: Vec<u8>, logger: &Sender<Vec<u8>>) {
    if stream.write_all(&response /* .as_bytes() */).is_err() {
        Server::log_message(logger, "[ERR] Error al enviar la respuesta.");
        return;
    }

    if stream.flush().is_err() {
        Server::log_message(logger, "[ERR] Error al enviar la respuesta.");
    }
}
