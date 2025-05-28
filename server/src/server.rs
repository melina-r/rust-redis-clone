use crate::commands::errors::CommandError;
use crate::commands::list_commands::list::*;
use crate::commands::set_commands::set::*;
use crate::{commands::string_commands::string::*, node::redis_node::Node};
use channels::channel_controller::ChannelController;
use server::logs::logger::{self, Logger};
use core::str;
use std::sync::mpsc::Sender;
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

const SERVER_ADDR: &str = "127.0.0.1:7882";

pub struct Server {
    listener: TcpListener,
    node: Arc<Mutex<Node>>,
    channel_controller: Arc<Mutex<ChannelController>>,
    log_channel: Sender<Vec<u8>>
}

impl Server {
    pub fn new() -> Option<Server> {
        let logger = Logger::new("logs.txt")?;
        let log_channel = logger.get_log_channel();

        let listener = match TcpListener::bind(SERVER_ADDR) {
            Ok(listener) => {
                //println!("Server conectado. Esperando conexiones...");
                if log_channel.send(b"[LOG] Server conectado. Esperando conexiones...".to_vec()).is_err() {
                    println!("Server conectado. Esperando conexiones..."); // TODO: manejar el error del logger
                };
                listener
            }
            Err(_) => {
                //println!("Hubo un error al levantar el servidor.");
                if log_channel.send(b"[LOG] Hubo un error al levantar el servidor.".to_vec()).is_err() {
                    println!("Hubo un error al levantar el servidor."); // TODO: manejar el error del logger
                };
                return None;
            }
        };

        let channel_controller = Arc::new(Mutex::new(ChannelController::new()));

        Some(Server {
            listener,
            node: Arc::new(Mutex::new(Node::new())),
            channel_controller,
            log_channel
        })
    }

    fn log_message(logger: &Sender<Vec<u8>>, message: &str) {
        if logger.send(message.as_bytes().to_vec()).is_err() {
            println!("{}", message); // TODO: manejar el error del logger
        };
    }

    fn conect_client(&self, stream: TcpStream) {
        //println!("Conexión establecida!");
        Server::log_message(&self.log_channel, "Conexion establecida!");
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
                    //println!("Hubo un error al aceptar la conexión.");
                    Server::log_message(&self.log_channel, "Hubo un error al aceptar la conexion.");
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

            //println!();
            let log = format!("[LOG] comando recibido: {}", data[0]);
            Server::log_message(&log_channel, &log);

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

        //println!("A punto de lanzar el thread del cliente: {}", id);
        let log = format!("A punto de lanzar el thread del cliente: {}", id);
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

            //println!("Desconectamos al cliente: {}", id);
            let log = format!("Desconectamos al cliente: {}", id);
            Server::log_message(&logger, &log);
        });
    }

    fn match_command(node: &mut Node, mut msg: Vec<String>, logger: &Sender<Vec<u8>>) -> Vec<u8> {
        let serializer = Serializer::new();
        let command = msg.remove(0).to_ascii_lowercase();
        match command.as_str() {
            "ping" => serializer.serialize_simple_string("Pong!"),
            "lpush" | "rpush" | "lpop" | "rpop" | "lset" | "lindex" | "linsert" | "ltrim"
            | "llen" | "lmove" | "lrem" | "lrange" => {
                //println!("List Command: {}", command);
                let log = format!("[LOG] List Command: {}", command);
                Server::log_message(logger, &log);
                Server::list_match_command(node, command.as_str(), msg, logger)
            }
            "sadd" | "scard" | "sdiff" | "sinter" | "sismember" | "smembers" | "smove" | "spop"
            | "srem" | "sunion" => {
                //println!()
                let log = format!("[LOG] Set Command: {}", command);
                Server::log_message(logger, &log);
                Server::set_match_command(node, command.as_str(), msg, logger)
            }
            "append" | "get" | "getdel" | "getrange" | "getset" | "set" | "strlen" | "mget"
            | "mset" | "incr" | "decr" => {
                //println!("String Command: {}", command);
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
                //println!("Lpush Command!");
                let log = format!("[LOG] Lpush Command: {}", command);
                Server::log_message(logger, &log);
                lpush(node, args)
            }
            "rpush" => {
                //println!("Rpush Command!");
                let log = format!("[LOG] Rpush Command: {}", command);
                Server::log_message(logger, &log);
                rpush(node, args)
            }
            "lpop" => {
                //println!("Lpop Command!");
                let log = format!("[LOG] Lpop Command: {}", command);
                Server::log_message(logger, &log);
                lpop(node, args)
            }
            "rpop" => {
                //println!("Rpop Command!");
                let log = format!("[LOG] Rpop Command: {}", command);
                Server::log_message(logger, &log);
                rpop(node, args)
            }
            "lset" => {
                //println!("Lset Command!");
                let log = format!("[LOG] Lset Command: {}", command);
                Server::log_message(logger, &log);
                lset(node, args)
            }
            "lindex" => {
                //println!("Lindex Command!");
                let log = format!("[LOG] Lindex Command: {}", command);
                Server::log_message(logger, &log);
                lindex(node, args)
            }
            "linsert" => {
                //println!("Linsert Command!");
                let log = format!("[LOG] Linsert Command: {}", command);
                Server::log_message(logger, &log);
                linsert(node, args)
            }
            "ltrim" => {
                //println!("Ltrim Command!");
                let log = format!("[LOG] Ltrim Command: {}", command);
                Server::log_message(logger, &log);
                ltrim(node, args)
            }
            "llen" => {
                //println!("Llen Command!");
                let log = format!("[LOG] Llen Command: {}", command);
                Server::log_message(logger, &log);
                llen(node, args)
            }
            "lmove" => {
                //println!("Lmove Command!");
                let log = format!("[LOG] Lmove Command: {}", command);
                Server::log_message(logger, &log);
                lmove(node, args)
            }
            "lrem" => {
                //println!("Lrem Command!");
                let log = format!("[LOG] Lrem Command: {}", command);
                Server::log_message(logger, &log);
                lrem(node, args)
            }
            "lrange" => {
                //println!("Lrange Command!");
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
                //println!("Sadd Command!");
                let log = format!("[LOG] Sadd Command: {}", command);
                Server::log_message(logger, &log);
                sadd(node, args)
            }
            "sinter" => {
                //println!("Sinter Command!");
                let log = format!("[LOG] Sinter Command: {}", command);
                Server::log_message(logger, &log);
                sinter(node, args)
            }
            "smembers" => {
                //println!("Smembers Command!");
                let log = format!("[LOG] Smembers Command: {}", command);
                Server::log_message(logger, &log);
                smember(node, args)
            }
            "scard" => {
                //println!("Scard Command!");
                let log = format!("[LOG] Scard Command: {}", command);
                Server::log_message(logger, &log);
                scard(node, args)
            }
            "sunion" => {
                //println!("Sunion Command!");
                let log = format!("[LOG] Sunion Command: {}", command);
                Server::log_message(logger, &log);
                sunion(node, args)
            }
            "sdiff" => {
                //println!("Sdiff Command!");
                let log = format!("[LOG] Sdiff Command: {}", command);
                Server::log_message(logger, &log);
                sdiff(node, args)
            }
            "sismember" => {
                //println!("Sismember Command!");
                let log = format!("[LOG] Sismember Command: {}", command);
                Server::log_message(logger, &log);
                sismember(node, args)
            }
            "smove" => {
                //println!("Smove Command!");
                let log = format!("[LOG] Smove Command: {}", command);
                Server::log_message(logger, &log);
                smove(node, args)
            }
            "srem" => {
                //println!("Srem Command!");
                let log = format!("[LOG] Srem Command: {}", command);
                Server::log_message(logger, &log);
                srem(node, args)
            }
            "spop" => {
                //println!("Spop Command!");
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
                //println!("append Command!");
                let log = format!("[LOG] append Command: {}", command);
                Server::log_message(logger, &log);
                append(node, args)
            }
            "get" => {
               // println!("get Command!");
                let log = format!("[LOG] get Command: {}", command);
                Server::log_message(logger, &log);
                get(node, args)
            }
            "getdel" => {
                //println!("getdel Command!");
                let log = format!("[LOG] getdel Command: {}", command);
                Server::log_message(logger, &log);
                getdel(node, args)
            }
            "getrange" => {
                //println!("getrange Command!");
                let log = format!("[LOG] getrange Command: {}", command);
                Server::log_message(logger, &log);
                getrange(node, args)
            }
            "getset" => {
                //println!("getset Command!");
                let log = format!("[LOG] getset Command: {}", command);
                Server::log_message(logger, &log);
                getset(node, args)
            }
            "set" => {
               // println!("set Command!");
                let log = format!("[LOG] set Command: {}", command);
                Server::log_message(logger, &log);
                set(node, args)
            }
            "strlen" => {
                //println!("strlen Command!");
                let log = format!("[LOG] strlen Command: {}", command);
                Server::log_message(logger, &log);
                strlen(node, args)
            }
            "mget" => {
                //println!("mget Command!");
                let log = format!("[LOG] mget Command: {}", command);
                Server::log_message(logger, &log);
                mget(node, args)
            }
            "mset" => {
                //println!("mset Command!");
                let log = format!("[LOG] mset Command: {}", command);
                Server::log_message(logger, &log);
                mset(node, args)
            }
            "incr" => {
                //println!("incr Command!");
                let log = format!("[LOG] incr Command: {}", command);
                Server::log_message(logger, &log);
                incr(node, args)
            }
            "decr" => {
                //println!("decr Command!");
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
        //println!("Channel Command: {}", command);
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
            //println!("Hubo un error al leer del socket.");
            Server::log_message(logger, "[ERR] Hubo un error al leer del socket.");
            usize::MIN
        }
    }
}

fn send_response(stream: &mut TcpStream, response: Vec<u8>, logger: &Sender<Vec<u8>>) {
    if stream.write_all(&response /* .as_bytes() */).is_err() {
        //println!("Error al enviar la respuesta.");
        Server::log_message(logger, "[ERR] Error al enviar la respuesta.");
        return;
    }

    if stream.flush().is_err() {
        //println!("Error al enviar la respuesta.")
        Server::log_message(logger, "[ERR] Error al enviar la respuesta.");
    }
}
