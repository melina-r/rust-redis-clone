use crate::commands::errors::CommandError;
use crate::commands::list_commands::list::*;
use crate::commands::set_commands::set::*;
use crate::commands::cluster_commands::cluster::*;
use crate::{commands::string_commands::string::*, node::redis_node::Node};
use channels::channel_controller::ChannelController;
use uuid::Uuid;
use std::str::FromStr;
use std::sync::mpsc::Sender;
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

pub struct Server {
    listener: TcpListener,
    node: Arc<Mutex<Node>>,
    channel_controller: Arc<Mutex<ChannelController>>,
    log_channel: Sender<Vec<u8>>,
    config: Config,
    is_master: bool
}

impl Server {
    pub fn new(conf_path: &str, replication: Option<&str>) -> Option<Server> {
        let config = match Config::build_config(conf_path){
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
        let log_node = log_channel.clone();
        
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
        
        // esto si quiero que mande el id
        // let master_id = match replication {
        //     Some(id) => {
        //         if let Ok(parsed_id) = Uuid::try_parse(id) {
        //             Some(parsed_id)
        //         } else {
        //             None
        //         }
        //     },
        //     None => None
        // };

        let mut master_ip = String::new();
        let mut master_port = String::new();
        if let Some(master_addr) = replication {
            let mut parts = master_addr.split(":");
            master_ip = parts.next().unwrap().to_string();
            master_port = parts.next().unwrap().to_string();
        }

        let node = match Node::new(
                Server::read_usize_value(config.get_for_server("node_port".to_string()))?,
                Server::read_ip_value(config.get_for_server("node_ip".to_string()))?,
                Server::read_usize_value(config.get_for_server("node_starting_hashlot".to_string()))?,
                Server::read_usize_value(config.get_for_server("node_finishing_hashlot".to_string()))?,
                log_channel.clone(),
                Ipv4Addr::from_str(&master_ip).ok(),
                master_port.parse::<u16>().ok(),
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

        if replication.is_some() {
            let log = format!("[LOG] Conectando al nodo maestro: {}", replication.unwrap());
            Server::log_message(&log_channel, &log);
            let mut node_ref = node.lock().unwrap();
            let master_ip = Ipv4Addr::from_str(&master_ip).unwrap();
            let master_port = master_port.parse::<u16>().unwrap();
            let _ = Node::connect_to_master(&mut node_ref, master_ip, master_port);

            let port_replication = port + 1000;
            let stream = match TcpListener::bind((ip, port_replication)) {
                Ok(stream) => {
                    println!("Estamos escuchando en : {}", stream.local_addr().unwrap());
                    Server::log_message(&log_channel, "[LOG] Conectado al nodo maestro. Esperando comandos...");
                    stream
                }
                Err(_) => {
                    Server::log_message(&log_channel, "[ERR] No se pudo conectar al nodo maestro.");
                    return None;
                }
            };

            let mut master_stream = match stream.accept() {
                Ok((stream, _)) => stream,
                Err(_) => {
                    Server::log_message(&log_channel, "[ERR] No se pudo aceptar la conexion del nodo maestro.");
                    return None;
                }
            };

            let log_repl = log_channel.clone();
            let node_repl = Arc::clone(&node);
            thread::spawn(move || {
                Server::log_message(&log_repl, "[LOG] Iniciando el thread de comandos del nodo maestro.");
                Server::handle_commands(&mut master_stream, &log_repl, node_repl);
            });
        }

        Some(Server {
            listener,
            node,
            channel_controller,
            log_channel: log_node,
            config,
            is_master: replication.is_none(),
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

    fn handle_commands(stream: &mut TcpStream, logger: &Sender<Vec<u8>>, node: Arc<Mutex<Node>>) {
        let mut buffer = [0; 1024];
        let mut bytes_read = read_from_stream(stream, &mut buffer, logger);
        while bytes_read != 0 {
            let data = match Server::handle_parser(&buffer, stream, logger) {
                Some(value) => value,
                None => return,
            };

            let log = format!("[LOG] comando recibido: {}", data[0]);
            Server::log_message(logger, &log);

            if let Ok(mut node) = node.lock() {
                node.broadcast_command(buffer.as_ref());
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

        let client_addr = match stream.peer_addr() {
            Ok(addr) => addr.to_string(),
            Err(_) => "Desconocido".to_string(),
        };
        let master_addr = match node.lock().unwrap().get_master_addr() {
            Some(addr) => addr,
            None => "N/A".to_string(),
        };

        thread::spawn(move || {
            let mut buffer = [0; 1024];
            let bytes_read = read_from_stream(&stream, &mut buffer, &logger);
            if bytes_read == 0 {
                return;
            }

            if client_addr == master_addr {
                let msg = format!(
                    "[LOG] Cliente {} conectado como MASTER. Direccion: {}",
                    id, client_addr
                );
                Server::log_message(&logger, &msg);
                Server::handle_commands(&mut stream, &logger, node)
            } else {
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
                                Server::handle_commands(&mut stream, &logger, node)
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
            }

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
            },
            "replicas" => {
                let log = format!("[LOG] Neighbors Command: {}", command);
                Server::log_message(logger, &log);
                match replicas(node, msg) {
                    Ok(response) => response,
                    Err(e) => serializer.serialize_error(e.to_string().as_str()),
                }
            },
            "lpush" | "rpush" | "lpop" | "rpop" | "lset" | "lindex" | "linsert" | "ltrim"
            | "llen" | "lmove" | "lrem" | "lrange" => {
                let log = format!("[LOG] List Command: {}", command);
                Server::log_message(logger, &log);
                Server::list_match_command(node, command.as_str(), msg, logger)
            }
            "sadd" | "scard" | "sdiff" | "sinter" | "sismember" | "smembers" | "smove" | "spop"
            | "srem" | "sunion" => {
                let log = format!("[LOG] Set Command: {}", command);
                Server::log_message(logger, &log);
                Server::set_match_command(node, command.as_str(), msg, logger)
            }
            "append" | "get" | "getdel" | "getrange" | "getset" | "set" | "strlen" | "mget"
            | "mset" | "incr" | "decr" => {
                let log = format!("[LOG] String Command: {}", command);
                Server::log_message(logger, &log);
                Server::string_match_command(node, command.as_str(), msg, logger)
            }
            _ => serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()),
        }
    }

    fn list_match_command(node: &mut Node, command: &str, args: Vec<String>, logger: &Sender<Vec<u8>>) -> Vec<u8> {
        let serializer = Serializer::new();
        let response = match command {
            "lpush" => {
                let log = format!("[LOG] Lpush Command: {}", command);
                Server::log_message(logger, &log);
                lpush(node, args)
            }
            "rpush" => {
                let log = format!("[LOG] Rpush Command: {}", command);
                Server::log_message(logger, &log);
                rpush(node, args)
            }
            "lpop" => {
                let log = format!("[LOG] Lpop Command: {}", command);
                Server::log_message(logger, &log);
                lpop(node, args)
            }
            "rpop" => {
                let log = format!("[LOG] Rpop Command: {}", command);
                Server::log_message(logger, &log);
                rpop(node, args)
            }
            "lset" => {
                let log = format!("[LOG] Lset Command: {}", command);
                Server::log_message(logger, &log);
                lset(node, args)
            }
            "lindex" => {
                let log = format!("[LOG] Lindex Command: {}", command);
                Server::log_message(logger, &log);
                lindex(node, args)
            }
            "linsert" => {
                let log = format!("[LOG] Linsert Command: {}", command);
                Server::log_message(logger, &log);
                linsert(node, args)
            }
            "ltrim" => {
                let log = format!("[LOG] Ltrim Command: {}", command);
                Server::log_message(logger, &log);
                ltrim(node, args)
            }
            "llen" => {
                let log = format!("[LOG] Llen Command: {}", command);
                Server::log_message(logger, &log);
                llen(node, args)
            }
            "lmove" => {
                let log = format!("[LOG] Lmove Command: {}", command);
                Server::log_message(logger, &log);
                lmove(node, args)
            }
            "lrem" => {
                let log = format!("[LOG] Lrem Command: {}", command);
                Server::log_message(logger, &log);
                lrem(node, args)
            }
            "lrange" => {
                let log = format!("[LOG] Lrange Command: {}", command);
                Server::log_message(logger, &log);
                lrange(node, args)
            }
            _ => Err(CommandError::InvalidCommand),
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str()),
        }
    }

    fn set_match_command(node: &mut Node, command: &str, args: Vec<String>, logger: &Sender<Vec<u8>>) -> Vec<u8> {
        let serializer = Serializer::new();
        let response = match command {
            "sadd" => {
                let log = format!("[LOG] Sadd Command: {}", command);
                Server::log_message(logger, &log);
                sadd(node, args)
            }
            "sinter" => {
                let log = format!("[LOG] Sinter Command: {}", command);
                Server::log_message(logger, &log);
                sinter(node, args)
            }
            "smembers" => {
                let log = format!("[LOG] Smembers Command: {}", command);
                Server::log_message(logger, &log);
                smember(node, args)
            }
            "scard" => {
                let log = format!("[LOG] Scard Command: {}", command);
                Server::log_message(logger, &log);
                scard(node, args)
            }
            "sunion" => {
                let log = format!("[LOG] Sunion Command: {}", command);
                Server::log_message(logger, &log);
                sunion(node, args)
            }
            "sdiff" => {
                let log = format!("[LOG] Sdiff Command: {}", command);
                Server::log_message(logger, &log);
                sdiff(node, args)
            }
            "sismember" => {
                let log = format!("[LOG] Sismember Command: {}", command);
                Server::log_message(logger, &log);
                sismember(node, args)
            }
            "smove" => {
                let log = format!("[LOG] Smove Command: {}", command);
                Server::log_message(logger, &log);
                smove(node, args)
            }
            "srem" => {
                let log = format!("[LOG] Srem Command: {}", command);
                Server::log_message(logger, &log);
                srem(node, args)
            }
            "spop" => {
                let log = format!("[LOG] Spop Command: {}", command);
                Server::log_message(logger, &log);
                spop(node, args)
            }
            _ => Err(CommandError::InvalidCommand),
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str()),
        }
    }

    fn string_match_command(node: &mut Node, command: &str, args: Vec<String>, logger: &Sender<Vec<u8>>) -> Vec<u8> {
        let serializer = Serializer::new();
        let response = match command {
            "append" => {
                let log = format!("[LOG] append Command: {}", command);
                Server::log_message(logger, &log);
                append(node, args)
            }
            "get" => {
                let log = format!("[LOG] get Command: {}", command);
                Server::log_message(logger, &log);
                get(node, args)
            }
            "getdel" => {
                let log = format!("[LOG] getdel Command: {}", command);
                Server::log_message(logger, &log);
                getdel(node, args)
            }
            "getrange" => {
                let log = format!("[LOG] getrange Command: {}", command);
                Server::log_message(logger, &log);
                getrange(node, args)
            }
            "getset" => {
                let log = format!("[LOG] getset Command: {}", command);
                Server::log_message(logger, &log);
                getset(node, args)
            }
            "set" => {
                let log = format!("[LOG] set Command: {}", command);
                Server::log_message(logger, &log);
                set(node, args)
            }
            "strlen" => {
                let log = format!("[LOG] strlen Command: {}", command);
                Server::log_message(logger, &log);
                strlen(node, args)
            }
            "mget" => {
                let log = format!("[LOG] mget Command: {}", command);
                Server::log_message(logger, &log);
                mget(node, args)
            }
            "mset" => {
                let log = format!("[LOG] mset Command: {}", command);
                Server::log_message(logger, &log);
                mset(node, args)
            }
            "incr" => {
                let log = format!("[LOG] incr Command: {}", command);
                Server::log_message(logger, &log);
                incr(node, args)
            }
            "decr" => {
                let log = format!("[LOG] decr Command: {}", command);
                Server::log_message(logger, &log);
                decr(node, args)
            }
            _ => Err(CommandError::InvalidCommand),
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str()),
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
