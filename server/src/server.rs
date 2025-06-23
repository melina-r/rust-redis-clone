use crate::commands::channels::channel::{publish_message, subscribe, unsubscribe, unsubscribe_for_all};
use crate::commands::cluster_commands::cluster::*;
use crate::commands::errors::CommandError;
use crate::logs::{log_debug, log_error, log_info, log_warning};
use crate::node::{self};
use crate::node::redis_node::Node;
use channels::channel_controller::ChannelController;
use node::master::Master;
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
const ALLOWED_COMMANDS: &str =
    "lpush rpush lpop rpop lset lindex linsert ltrim llen lmove lrem lrange 
                                sadd scard sdiff sinter sismember smembers smove spop srem sunion
                                append get getdel getrange getset set strlen mget mset incr decr";



pub struct Server {
    listener: TcpListener,
    node: Arc<Mutex<Node>>,
    channel_controller: Arc<Mutex<ChannelController>>,
    log_channel: Sender<Vec<u8>>,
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

        let mut master = None;
        let mut master_clone = None;
        let master_ip;
        let master_port;
        if let Some(master_addr) = replication {
            log_debug!(log_channel, "Tenemos que conectarnos con el master: {}, en el NEW SERVER", master_addr);
            let mut parts = master_addr.split(':');
            master_ip = match parts.next() {
                Some(ip) => Ipv4Addr::from_str(ip).ok()?,
                None => {
                    log_error!(
                        log_channel,
                        "No se pudo obtener la IP de la replica: {}",
                        master_addr
                    );
                    return None;
                }
            };
            master_port = match parts.next() {
                Some(port_str) => port_str.parse::<u16>().ok()?,
                None => {
                    log_error!(
                        log_channel,
                        "No se pudo obtener el puerto de la replica: {}",
                        master_addr
                    );
                    return None;
                }
            };

            log_info!(
                log_channel,
                "A punto de conectar al nodo maestro: {}:{}",
                master_ip,
                master_port
            );
            let master_instance = Master::new(master_ip, master_port);
            log_debug!(log_channel, "Instancia de Master creada");
            master_clone = Some(master_instance.clone());
            master = Some(master_instance);
        }

        let node = match Node::new(
            Server::read_usize_value(config.get_for_server("node_port".to_string())).unwrap(),
            Server::read_ip_value(config.get_for_server("node_ip".to_string())).unwrap(),
            Server::read_usize_value(config.get_for_server("node_starting_hashlot".to_string()))?,
            Server::read_usize_value(config.get_for_server("node_finishing_hashlot".to_string()))?,
            log_channel.clone(),
            master,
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

        println!("DEBUG: Por entrar al if para recibir comandos del master.");
        log_debug!(log_channel, "Por entrar al if para recibir comandos del master.");
        if let Some(master) = master_clone {
            log_debug!(log_channel, "Tenemos un nodo maestro, vamos a recibir comandos de él.");
            println!("DEBUG: Tenemos un nodo maestro, vamos a recibir comandos de él.");
            let log_repl = log_channel.clone();
            let node_repl = Arc::clone(&node);
            let mut master_stream = match master.start_replication(
                ip,
                port,
                node_repl.clone(),
                log_repl.clone()
            ) {
                Some(stream) => stream,
                None => {
                    log_error!(log_repl, "No se pudo conectar al nodo maestro.");
                    println!("[ERR] No se pudo conectar al nodo maestro.");
                    return None;
                }
            };

            log_debug!(log_repl, "Lanzando thread para manejar comandos del nodo maestro...");
            println!("DEBUG: Lanzando thread para manejar comandos del nodo maestro...");
            let handler = thread::spawn(move || {
                log_info!(
                    &log_repl,
                    "Iniciando el thread de comandos del nodo maestro."
                );
                println!("DEBUG: Iniciando el thread de comandos del nodo maestro.");
                Server::handle_commands(&mut master_stream, &log_repl, node_repl);
            });

            match handler.join() {
                Ok(_) => println!("DEBUG: Thread de comandos del nodo maestro finalizado correctamente."),
                Err(e) => {
                    println!("[ERR] Error al manejar comandos del nodo maestro: {:?}", e);
                }
            }
        }

        Some(Server {
            listener,
            node,
            channel_controller,
            log_channel: log_node,
        })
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
        if let Ok(node) =self.node.lock() {
            if node.is_master() {
                log_info!(self.log_channel, "El nodo es MASTER. Aceptando conexiones de clientes.");
            } else {
                log_info!(self.log_channel, "El nodo es REPLICA. No se aceptan conexiones de clientes.");
                return;
            }
        } else {
            log_error!(self.log_channel, "No se pudo bloquear el nodo para aceptar clientes.");
            return;
        }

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
            println!("DEBUG: Comando recibido: {}", data[0]);
            if let Ok(mut node) = node.lock() {
                node.broadcast_command(buffer.as_ref());
                let response = Server::match_command(&mut node, data, logger);
                node.save_to_file();
                send_response(stream, response, logger);
                log_debug!(
                    logger,
                    "Comando procesado y respuesta enviada al cliente en handle_commands."
                );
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
        if let Ok(ctrl) = controller.lock() {
            let _ = unsubscribe_for_all(ctrl, id);
        }
        log_warning!(logger, "Se ha cerrado la conexion de canales con el cliente {}", id);
    }

    fn generate_id() -> String {
        if let Ok(timestamp) = SystemTime::now().duration_since(UNIX_EPOCH) {
            format!("{}", timestamp.as_nanos())
        } else {
            "0".to_string()
        }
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
        let master_addr = if let Ok(node_ref) = node.lock() {
            if let Some(addr) = node_ref.get_master_addr() {
                addr
            } else {
                "N/A".to_string()
            }
        } else {
            "N/A".to_string()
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
            _ => match ALLOWED_COMMANDS.contains(&command) {
                true => {
                    match node.execute_command(command, msg) {
                        Ok(response) => response,
                        Err(e) => serializer.serialize_error(e.to_string().as_str()),
                    }
                },
                false => {
                    serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str())
                }
            },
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
    log_debug!(
        logger,
        "Enviando respuesta al cliente: {} bytes",
        response.len()
    );
    if stream.write_all(&response /* .as_bytes() */).is_err() {
        log_error!(logger, "Error al enviar la respuesta: {:?}", response);
        return;
    }

    if stream.flush().is_err() {
        log_error!(logger, "Error al enviar la respuesta: {:?}", response);
    }

    log_debug!(logger, "Respuesta enviada correctamente.");
}
