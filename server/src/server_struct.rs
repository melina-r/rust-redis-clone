use crate::commands::channels::channel::{publish_message, subscribe, unsubscribe};
use crate::commands::cluster_commands::cluster::*;
use crate::commands::errors::CommandError;
use crate::commands::list_commands::list::*;
use crate::commands::set_commands::set::*;
use crate::logs::{log_error, log_info};
use crate::{commands::string_commands::string::*, node::redis_node::Node};
use channels::channel_controller::ChannelController;
use core::str;
use protocol::parser::Parser;
use protocol::resp_value::RespValue;
use protocol::serializer::Serializer;
use server::config::config_struct::{Config, ConfigParameter};
use server::logs::logger::Logger;
use std::net::Ipv4Addr;
use std::str::FromStr;
use std::sync::mpsc::Sender;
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
    is_master: bool,
}

impl Server {
    pub fn new(conf_path: &str, replication: Option<&str>) -> Option<Server> {
        let config = match Config::build_config(conf_path) {
            Ok(config) => config,
            Err(_) => {
                println!("[ERR] Hubo un error al ingresar archivo config.");
                return None;
            }
        };
        let ip = Server::read_ip_value(config.get_for_server("ip".to_string()))?;
        let port = Server::read_usize_value(config.get_for_server("port".to_string()))?;
        let log_file = Server::read_string_value(config.get_for_server("log_file".to_string()))?;

        let logger = Logger::new(&log_file)?;
        let log_channel = logger.get_log_channel();
        let log_node = log_channel.clone();

        let listener = match TcpListener::bind((ip, port)) {
            Ok(listener) => {
                log_info!(log_channel, "Server conectado. Esperando conexiones...");
                listener
            }
            Err(_) => {
                log_info!(
                    log_channel,
                    "No se pudo levantar el servidor en {}:{}",
                    ip,
                    port
                );
                return None;
            }
        };

        let channel_controller = Arc::new(Mutex::new(ChannelController::new()));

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
        ) {
            Some(node) => {
                log_info!(log_channel, "Nodo creado con ID: {}", node.get_id());
                Arc::new(Mutex::new(node))
            }
            None => {
                log_error!(log_channel, "No se pudo crear el nodo.");
                return None;
            }
        };

        if replication.is_some() {
            Server::start_replication(
                ip,
                port,
                &master_ip,
                &master_port,
                Arc::clone(&node),
                log_node.clone(),
            );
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

    fn start_replication(
        self_ip: Ipv4Addr,
        self_port: u16,
        master_ip: &str,
        master_port: &str,
        node: Arc<Mutex<Node>>,
        log_channel: Sender<Vec<u8>>,
    ) {
        log_info!(log_channel, "Conectando al nodo maestro: {}", master_ip);
        let mut node_ref = node.lock().unwrap();
        let master_ip = Ipv4Addr::from_str(master_ip).unwrap();
        let master_port = master_port.parse::<u16>().unwrap();
        let _ = Node::connect_to_master(&mut node_ref, master_ip, master_port);

        let port_replication = self_port + 1000;
        let stream = match TcpListener::bind((self_ip, port_replication)) {
            Ok(stream) => {
                log_info!(
                    log_channel,
                    "Escuchando en el puerto de replicacion: {}",
                    port_replication
                );
                stream
            }
            Err(_) => {
                log_error!(log_channel, "No se pudo levantar el puerto de replicacion.");
                return;
            }
        };

        let mut master_stream = match stream.accept() {
            Ok((stream, _)) => stream,
            Err(_) => {
                log_error!(
                    log_channel,
                    "No se pudo aceptar la conexion del nodo maestro."
                );
                return;
            }
        };

        let log_repl = log_channel.clone();
        let node_repl = Arc::clone(&node);
        thread::spawn(move || {
            log_info!(
                &log_repl,
                "Iniciando el thread de comandos del nodo maestro."
            );
            Server::handle_commands(&mut master_stream, &log_repl, node_repl);
        });
    }

    fn read_ip_value(mut values: Vec<ConfigParameter>) -> Option<Ipv4Addr> {
        let value = values.remove(0);
        if let ConfigParameter::ParamIpv4(val) = value {
            return Some(val);
        }
        None
    }

    fn read_usize_value(mut values: Vec<ConfigParameter>) -> Option<u16> {
        let value = values.remove(0);
        if let ConfigParameter::ParamUsize(val) = value {
            return Some(val as u16);
        }
        None
    }

    fn read_string_value(mut values: Vec<ConfigParameter>) -> Option<String> {
        let value = values.remove(0);
        if let ConfigParameter::ParamString(val) = value {
            return Some(val as String);
        }
        None
    }

    fn conect_client(&self, stream: TcpStream) {
        log_info!(self.log_channel, "Conexión establecida");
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
                    log_error!(self.log_channel, "Hubo un error al aceptar la conexion.");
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

    fn handle_parser(
        buffer: &[u8; 1024],
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
    ) -> Option<Vec<String>> {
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

            log_info!(logger, "Comando recibido: {}", data[0]);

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

        log_info!(&logger, "A punto de lanzar el thread del cliente: {}", id);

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
                log_info!(
                    &logger,
                    "Cliente {} conectado como MASTER. Direccion: {}",
                    id,
                    client_addr
                );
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

            log_info!(
                &logger,
                "Cliente {} desconectado. Direccion: {}",
                id,
                client_addr
            );
        });
    }

    fn match_command(node: &mut Node, mut msg: Vec<String>, logger: &Sender<Vec<u8>>) -> Vec<u8> {
        let serializer = Serializer::new();
        let command = msg.remove(0).to_ascii_lowercase();
        log_info!(logger, "Comando recibido: {}", command);
        match command.as_str() {
            "ping" => serializer.serialize_simple_string("Pong!"),
            "meet" => match meet(node, msg) {
                Ok(response) => response,
                Err(e) => serializer.serialize_error(e.to_string().as_str()),
            },
            "neighbors" => match neighbors(node, msg) {
                Ok(response) => response,
                Err(e) => serializer.serialize_error(e.to_string().as_str()),
            },
            "replicas" => match replicas(node, msg) {
                Ok(response) => response,
                Err(e) => serializer.serialize_error(e.to_string().as_str()),
            },
            "lpush" | "rpush" | "lpop" | "rpop" | "lset" | "lindex" | "linsert" | "ltrim"
            | "llen" | "lmove" | "lrem" | "lrange" => {
                Server::list_match_command(node, command.as_str(), msg, logger)
            }
            "sadd" | "scard" | "sdiff" | "sinter" | "sismember" | "smembers" | "smove" | "spop"
            | "srem" | "sunion" => Server::set_match_command(node, command.as_str(), msg, logger),
            "append" | "get" | "getdel" | "getrange" | "getset" | "set" | "strlen" | "mget"
            | "mset" | "incr" | "decr" => {
                Server::string_match_command(node, command.as_str(), msg, logger)
            }
            _ => serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()),
        }
    }

    fn list_match_command(
        node: &mut Node,
        command: &str,
        args: Vec<String>,
        logger: &Sender<Vec<u8>>,
    ) -> Vec<u8> {
        let serializer = Serializer::new();
        log_info!(logger, "Comando de lista recibido: {}", command);
        let response = match command {
            "lpush" => lpush(node, args),
            "rpush" => rpush(node, args),
            "lpop" => lpop(node, args),
            "rpop" => rpop(node, args),
            "lset" => lset(node, args),
            "lindex" => lindex(node, args),
            "linsert" => linsert(node, args),
            "ltrim" => ltrim(node, args),
            "llen" => llen(node, args),
            "lmove" => lmove(node, args),
            "lrem" => lrem(node, args),
            "lrange" => lrange(node, args),
            _ => Err(CommandError::InvalidCommand),
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str()),
        }
    }

    fn set_match_command(
        node: &mut Node,
        command: &str,
        args: Vec<String>,
        logger: &Sender<Vec<u8>>,
    ) -> Vec<u8> {
        log_info!(logger, "Comando de set recibido: {}", command);
        let serializer = Serializer::new();
        let response = match command {
            "sadd" => sadd(node, args),
            "sinter" => sinter(node, args),
            "smembers" => smember(node, args),
            "scard" => scard(node, args),
            "sunion" => sunion(node, args),
            "sdiff" => sdiff(node, args),
            "sismember" => sismember(node, args),
            "smove" => smove(node, args),
            "srem" => srem(node, args),
            "spop" => spop(node, args),
            _ => Err(CommandError::InvalidCommand),
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str()),
        }
    }

    fn string_match_command(
        node: &mut Node,
        command: &str,
        args: Vec<String>,
        logger: &Sender<Vec<u8>>,
    ) -> Vec<u8> {
        log_info!(logger, "Comando de string recibido: {}", command);
        let serializer = Serializer::new();
        let response = match command {
            "append" => append(node, args),
            "get" => get(node, args),
            "getdel" => getdel(node, args),
            "getrange" => getrange(node, args),
            "getset" => getset(node, args),
            "set" => set(node, args),
            "strlen" => strlen(node, args),
            "mget" => mget(node, args),
            "mset" => mset(node, args),
            "incr" => incr(node, args),
            "decr" => decr(node, args),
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
        log_info!(logger, "Comando de canal recibido: {}", command);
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

fn read_from_stream(
    mut stream: &TcpStream,
    buffer: &mut [u8; 1024],
    logger: &Sender<Vec<u8>>,
) -> usize {
    match stream.read(buffer) {
        Ok(value) => value,
        Err(_) => {
            log_error!(logger, "Hubo un error al leer del socket.");
            usize::MIN
        }
    }
}

fn send_response(stream: &mut TcpStream, response: Vec<u8>, logger: &Sender<Vec<u8>>) {
    if stream.write_all(&response /* .as_bytes() */).is_err() {
        log_error!(logger, "Error al enviar la respuesta: {:?}", response);
        return;
    }

    if stream.flush().is_err() {
        log_error!(logger, "Error al enviar la respuesta: {:?}", response);
    }
}
