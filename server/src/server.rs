use crate::commands::channels::channel::{
    publish_message, subscribe, unsubscribe, unsubscribe_for_all,
};
use crate::commands::cluster_commands::cluster::*;
use crate::commands::errors::CommandError;
use crate::logs::{log_debug, log_error, log_info, log_warning};
use crate::node::redis_node::Node;
use crate::node::{self};
use channels::channel_controller::ChannelController;
use core::str;
use encrypted_connection::encryption::{decrypt_message, encrypt_message};
use node::master::Master;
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

        let master = if let Some(master_addr) = replication {
            log_info!(
                log_channel,
                "Iniciando replicación con el master: {}",
                master_addr
            );
            if let Some(master) = Server::create_master(master_addr, &log_channel) {
                log_info!(log_channel, "Master creado correctamente.");
                Some(master)
            } else {
                log_error!(log_channel, "No se pudo crear el master.");
                None
            }
        } else {
            None
        };

        let channel_controller = Arc::new(Mutex::new(ChannelController::new()));

        let node = match Node::new(
            Server::read_usize_value(config.get_for_server("node_port".to_string())).unwrap(),
            Server::read_ip_value(config.get_for_server("node_ip".to_string())).unwrap(),
            Server::read_usize_value(config.get_for_server("node_starting_hashlot".to_string()))?,
            Server::read_usize_value(config.get_for_server("node_finishing_hashlot".to_string()))?,
            log_channel.clone(),
            master.clone(),
            Server::read_string_value(config.get_for_server("persistencia".to_string()))?,
        ) {
            Some(mut node) => {
                log_info!(log_channel, "Nodo creado con ID: {}", node.get_id());
                node.load_from_file();
                Arc::new(Mutex::new(node))
            }
            None => {
                log_error!(log_channel, "No se pudo crear el nodo.");
                return None;
            }
        };

        if replication.is_some() {
            let node_repl = Arc::clone(&node);

            if let Some(master) = master {
                Server::start_replication(ip, port, node_repl.clone(), &master, &log_channel);
            } else {
                log_error!(&log_channel, "No se encontró el nodo master.");
                return None;
            }
        }

        Some(Server {
            listener,
            node,
            channel_controller,
            log_channel: log_node,
        })
    }

    fn create_master(master_addr: &str, log_channel: &Sender<Vec<u8>>) -> Option<Master> {
        let mut parts = master_addr.split(':');
        let master_ip = match parts.next() {
            Some(ip) => Ipv4Addr::from_str(ip).ok()?,
            None => {
                log_error!(
                    log_channel,
                    "No se pudo obtener la IP del master: {}",
                    master_addr
                );
                return None;
            }
        };
        let master_port = match parts.next() {
            Some(port_str) => port_str.parse::<u16>().ok()?,
            None => {
                log_error!(
                    log_channel,
                    "No se pudo obtener el puerto del master: {}",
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
        Some(master_instance)
    }

    fn open_replication_port(
        self_ip: Ipv4Addr,
        self_port: u16,
        logger: &Sender<Vec<u8>>,
    ) -> Option<TcpListener> {
        let port_replication = self_port + 1000;
        match TcpListener::bind((self_ip, port_replication)) {
            Ok(stream) => {
                log_info!(
                    logger,
                    "Escuchando comandos del master en el puerto de replicacion: {}:{}",
                    self_ip,
                    port_replication
                );
                Some(stream)
            }
            Err(_) => {
                log_error!(logger, "No se pudo levantar el puerto de replicacion.");
                None
            }
        }
    }

    fn start_replication(
        self_ip: Ipv4Addr,
        self_port: u16,
        node: Arc<Mutex<Node>>,
        master: &Master,
        logger: &Sender<Vec<u8>>,
    ) {
        let listener = match Server::open_replication_port(self_ip, self_port, logger) {
            Some(listener) => listener,
            None => {
                log_error!(
                    logger,
                    "No se pudo abrir el puerto de recepción de comandos."
                );
                return;
            }
        };

        if let Ok(node_guard) = node.lock() {
            log_debug!(
                logger,
                "Vamos a conectar al nodo master: {} dentro del start_replication del server",
                master.get_addr()
            );
            master.connect_to_master(node_guard.get_cluster_info(), logger.clone());
        } else {
            log_error!(
                logger,
                "No se pudo bloquear el nodo para iniciar la replicación."
            );
            return;
        }

        let log = logger.clone();
        let master_addr = master.get_addr();
        thread::spawn(move || {
            for stream_recieved in listener.incoming() {
                match stream_recieved {
                    Ok(mut master_stream) => {
                        log_info!(
                            log,
                            "Conexion establecida con el nodo maestro: {}",
                            master_addr
                        );

                        log_debug!(log, "Pudimos conectar al nodo master.");
                        Server::handle_commands(&mut master_stream, &log, node.clone(), false);
                        log_debug!(log, "Terminamos de manejar los comandos del nodo maestro.");
                    }
                    Err(e) => {
                        log_error!(
                            log,
                            "No se pudo establecer la conexion con el nodo maestro. Error: {}",
                            e
                        );
                        continue;
                    }
                }
            }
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
        if let Ok(node) = self.node.lock() {
            if node.is_master() {
                log_info!(
                    self.log_channel,
                    "El nodo es MASTER. Aceptando conexiones de clientes."
                );
            } else {
                log_info!(
                    self.log_channel,
                    "El nodo es REPLICA. No se deben aceptar conexiones de clientes."
                );
            }
        } else {
            log_error!(
                self.log_channel,
                "No se pudo bloquear el nodo para aceptar clientes."
            );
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
        buffer: &[u8; 2048],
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

    fn handle_commands(
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
        node: Arc<Mutex<Node>>,
        allow_write: bool,
    ) {
        let mut buffer = [0; 2048];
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
                let response = Server::match_command(&mut node, data, logger, allow_write);
                node.save_to_file();
                send_response(stream, response, logger);
            }
            bytes_read = read_from_stream(stream, &mut buffer, logger);
        }
        log_warning!(logger, "Se ha cerrado la conexion con el cliente.");
    }

    fn handle_channels(
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
        controller: Arc<Mutex<ChannelController>>,
        id: &String,
    ) {
        let mut buffer = [0; 2048];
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
        log_warning!(
            logger,
            "Se ha cerrado la conexion de canales con el cliente {}",
            id
        );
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
            let mut buffer = [0; 2048];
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
                Server::handle_commands(&mut stream, &logger, node, true)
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
                                Server::handle_commands(&mut stream, &logger, node, true)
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

    fn match_command(
        node: &mut Node,
        mut msg: Vec<String>,
        logger: &Sender<Vec<u8>>,
        allow_write: bool,
    ) -> Vec<u8> {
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
                true => match node.execute_command(command, msg, allow_write) {
                    Ok(response) => response,
                    Err(e) => serializer.serialize_error(e.to_string().as_str()),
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
    buffer: &mut [u8; 2048],
    logger: &Sender<Vec<u8>>,
) -> usize {
    match stream.read(buffer) {
        Ok(value) => {
            let msg = decrypt_message(&buffer[..value]).unwrap_or_else(|_| {
                println!("Error al desencriptar el mensaje");
                buffer[..value].to_vec()
            });
            let msg_len = msg.len().min(buffer.len());
            buffer[..msg_len].copy_from_slice(&msg[..msg_len]);

            msg_len
        }
        Err(_) => {
            log_error!(logger, "Hubo un error al leer del socket.");
            usize::MIN
        }
    }
}

fn send_response(stream: &mut TcpStream, response: Vec<u8>, logger: &Sender<Vec<u8>>) {
    let msg = encrypt_message(&response).unwrap_or_else(|_| {
        println!("Error al encriptar el mensaje");
        response.clone()
    });

    if stream.write_all(&msg /* .as_bytes() */).is_err() {
        log_error!(logger, "Error al enviar la respuesta: {:?}", response);
        return;
    }

    if stream.flush().is_err() {
        log_error!(logger, "Error al enviar la respuesta: {:?}", response);
    }
}
