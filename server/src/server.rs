use core::str;
use std::{
    io::{Read, Write}, net::{Shutdown, TcpListener, TcpStream}, sync::MutexGuard, thread::{self}, time::{SystemTime, UNIX_EPOCH}
};
use channels::channel_controller::ChannelController;
use protocol::parser::Parser;
use protocol::resp_value::RespValue;
use protocol::serializer::Serializer;
use server::commands::channels::channel::{publish_message, subscribe, unsubscribe};
use crate::{commands::string::string::*, node::node::Node};
use crate::commands::list::list::*;
use crate::commands::set::set::*;
use crate::commands::errors::CommandError;
use std::sync::{Arc, Mutex};

const SERVER_ADDR: &str = "127.0.0.1:7882";
const SERVER_CLUSTER_ADDR: &str = "127.0.0.1:17882";

pub struct Server {
    listener: TcpListener,
    cluster_listener: TcpListener,
    node: Arc<Mutex<Node>>,
    channel_controller: Arc<Mutex<ChannelController>>,
}

impl Server {
    pub fn new() -> Option<Server> {
        let listener = match TcpListener::bind(SERVER_ADDR) {
            Ok(listener) => {
                println!("Server conectado. Esperando conexiones...");
                listener
            },
            Err(_) => {
                println!("Hubo un error al levantar el servidor.");
                return None;
            }
        };

        let cluster_listener = match TcpListener::bind(SERVER_CLUSTER_ADDR) {
            Ok(listener) => {
                println!("Server conectado a puerto cluster. Esperando conexiones de otros nodos...");
                listener
            },
            Err(_) => {
                println!("Hubo un error al levantar el servidor.");
                return None;
            }
        };

        let channel_controller = Arc::new(Mutex::new(ChannelController::new()));

        Some(Server{ 
            listener,
            cluster_listener,
            node: Arc::new(Mutex::new(Node::new())),
            channel_controller
        })
    }

    fn conect_client(&self, stream: TcpStream) {
        println!("Conexión establecida!");
        self.handle_connection(stream);
    }

    pub fn accept_clients(&self) {
        for stream in self.listener.incoming() {
            match stream {
                Ok(val) => {
                    self.conect_client(val);
                },
                Err(_) => {
                    println!("Hubo un error al aceptar la conexión.");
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
                    let e = serializer.serialize_error("El Redis Server debe recibir un array de bulk strings");
                    let _ = stream.write_all(&e);
                    return None;
                }
            }
        }
        Some(data)
    }

    fn handle_parser(buffer: &[u8;1024], stream: &mut TcpStream) -> Option<Vec<String>> {
        let mut parser = Parser::new();
        let serializer: Serializer = Serializer::new();
        match parser.parse(buffer) {
            Ok((parse_result, _)) => {
                let msg_parsed = parse_result;

                match msg_parsed {
                    RespValue::Array(Some(items)) => {
                        let data = Server::get_data_from_message(items, stream)?;
                        return Some(data);
                    },
                    _ => {
                        let e = serializer.serialize_error("El Redis Server debe recibir un array de bulk strings");
                        let _ = stream.write_all(&e);
                        return None;
                    }
                }
            },
            Err(err) => {
                let err_msg = err.to_string();
                let resp_bytes = serializer.serialize_error(&err_msg);
                send_response(stream, resp_bytes);
            }
        }

        None
    }

    fn handle_commands(stream: &mut TcpStream, node: Arc<Mutex<Node>>) {
        let mut buffer = [0; 1024];
        let mut bytes_read = read_from_stream(stream, &mut buffer);
        while bytes_read != 0 {
            let data = match Server::handle_parser(&buffer, stream) {
                Some(value) => value,
                None => return,
            };
            println!("comando recibido: {}", data[0]);
            if let Ok(mut node) = node.lock() {
                let response = Server::match_command(&mut node, data);
                //println!("{}", String::from_utf8_lossy(&response));
                send_response(stream, response);
                
            }
            bytes_read = read_from_stream(stream, &mut buffer);
        }
    }

    fn handle_channels(stream: &mut TcpStream, controller: Arc<Mutex<ChannelController>>, id: &String) {
        let mut buffer = [0; 1024];
        let mut bytes_read = read_from_stream(stream, &mut buffer);

        while bytes_read != 0 {
            let data = match Server::handle_parser(&buffer, stream) {
                Some(value) => value,
                None => return,
            };

            if let Ok(ctrl) = controller.lock() {
                let response = Server::match_channel_command(data, ctrl, stream, id);
                //println!("{}", String::from_utf8_lossy(&response));

                if let Some(msg) = response {
                    send_response(stream, msg);
                }
            }
            bytes_read = read_from_stream(stream, &mut buffer);
        }
    }

    fn generate_id() -> String {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{}", timestamp)
    }

    fn handle_node_connection(&self, mut stream: TcpStream){
        thread::spawn(move || {
            let mut buffer = [0; 1024];
        })
    }

    pub fn accept_nodes(&self){
        for stream in self.cluster_listener.incoming() {
            match stream {
                Ok(val) => {
                    self.handle_node_connection(val);
                },
                Err(_) => {
                    println!("Hubo un error al aceptar la conexión.");
                    return;
                } 
            };
        }
    }

    fn handle_connection(&self, mut stream: TcpStream) {
        let node = Arc::clone(&self.node); // Clonar la referencia compartida
        let controller = self.channel_controller.clone();
        let id = Server::generate_id();

        println!("A punto de lanzar el thread del cliente: {}", id);
        thread::spawn(move || {
            let mut buffer = [0; 1024];
            let bytes_read = read_from_stream(&stream, &mut buffer);
            if bytes_read == 0 {
                return;
            }

            match Server::handle_parser(&buffer, &mut stream) {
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
                            send_response(&mut stream, response);
                            Server::handle_channels(&mut stream, controller, &id)
                        },
                        "comandos" => {
                            let msg: &str = "Interfaz de comando. Ingrese su comando: ";
                            let response = serializer.serialize_simple_string(msg);
                            send_response(&mut stream, response);
                            Server::handle_commands(&mut stream, node)
                        },
                        _ => {
                            let error: &str = "No ingresó ningún comando válido. Adios!";
                            let response = serializer.serialize_simple_string(error);
                            send_response(&mut stream, response);
                        }
                    }
                },
                None => return
            };
    
            let _ = stream.shutdown(Shutdown::Both);
            println!("Desconectamos al cliente: {}", id);
        });
    }

    fn match_command(node: &mut Node, mut msg: Vec<String>) -> Vec<u8> {
        let serializer = Serializer::new();
        let command = msg.remove(0);
        match command.as_str() {
            "ping"=> {
                serializer.serialize_simple_string("Pong!")
            },
            "lpush" | "rpush" | "lpop" | "rpop" | "lset" | "lindex" | "linsert" | "ltrim" | "llen" | "lmove" | "lrem" | "lrange" => {
                println!("List Command: {}", command);
                Server::list_match_command(node, command.as_str(), msg)
            }
            "sadd" | "scard" | "sdiff" | "sinter" | "sismember" | "smembers" | "smove" | "spop" | "srem" | "sunion" => {
                println!("Set Command: {}", command);
                Server::set_match_command(node, command.as_str(), msg)
            }
            "append" | "get" | "getdel" | "getrange" | "getset" | "set" | "strlen" | "mget" | "mset" | "incr" | "decr"=> {
                println!("String Command: {}", command);
                Server::string_match_command(node, command.as_str(), msg)
            }
            _ => {
                serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str())
            },
        }
    }

    fn list_match_command(node: &mut Node, command: &str, args: Vec<String>) -> Vec<u8> {
        let serializer = Serializer::new();
        let response = match command {
            "lpush" => {
                println!("Lpush Command!");
                lpush(node, args)
            },
            "rpush" => {
                println!("Rpush Command!");
                rpush(node, args)
            },
            "lpop" => {
                println!("Lpop Command!");
                lpop(node, args)
            },
            "rpop" => {
                println!("Rpop Command!");
                rpop(node, args)
            },
            "lset" => {
                println!("Lset Command!");
                lset(node, args)
            },
            "lindex" => {
                println!("Lindex Command!");
                lindex(node, args)
            },
            "linsert" => {
                println!("Linsert Command!");
                linsert(node, args)
            },
            "ltrim" => {
                println!("Ltrim Command!");
                ltrim(node, args)
            },
            "llen" => {
                println!("Llen Command!");
                llen(node, args)
            },
            "lmove" => {
                println!("Lmove Command!");
                lmove(node, args)
            },
            "lrem" => {
                println!("Lrem Command!");
                lrem(node, args)
            },
            "lrange" => {
                println!("Lrange Command!");
                lrange(node, args)
            },
            _ => {
                Err(CommandError::InvalidCommand)
            }
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str())
        }

    }

    fn set_match_command(node: &mut Node, command: &str, args: Vec<String>) -> Vec<u8> {
        let serializer = Serializer::new();
        let response = match command {
            "sadd" => {
                println!("Sadd Command!");
                sadd(node, args)
            },
            "sinter" => {
                println!("Sinter Command!");
                sinter(node, args)
            },
            "smembers" => {
                println!("Smembers Command!");
                smember(node, args)
            },
            "scard" => {
                println!("Scard Command!");
                scard(node, args)
            },
            "sunion" => {
                println!("Sunion Command!");
                sunion(node, args)
            },
            "sdiff" => {
                println!("Sdiff Command!");
                sdiff(node, args)
            },
            "sismember" => {
                println!("Sismember Command!");
                sismember(node, args)
            },
            "smove" => {
                println!("Smove Command!");
                smove(node, args)
            },
            "srem" => {
                println!("Srem Command!");
                srem(node, args)
            },
            "spop" => {
                println!("Spop Command!");
                spop(node, args)
            },
            _ => {
                Err(CommandError::InvalidCommand)
            }
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str())
        }

    }

    fn string_match_command(node: &mut Node, command: &str, args: Vec<String>) -> Vec<u8> {
        let serializer = Serializer::new();
        let response = match command {
            "append" => {
                println!("append Command!");
                append(node, args)
            },
            "get" => {
                println!("get Command!");
                get(node, args)
            },
            "getdel" => {
                println!("getdel Command!");
                getdel(node, args)
            },
            "getrange" => {
                println!("getrange Command!");
                getrange(node, args)
            },
            "getset" => {
                println!("getset Command!");
                getset(node, args)
            },
            "set" => {
                println!("set Command!");
                set(node, args)
            },
            "strlen" => {
                println!("strlen Command!");
                strlen(node, args)
            },
            "mget" => {
                println!("mget Command!");
                mget(node, args)
            },
            "mset" => {
                println!("mset Command!");
                mset(node, args)
            },
            "incr" => {
                println!("incr Command!");
                incr(node, args)
            },
            "decr" => {
                println!("decr Command!");
                decr(node, args)
            },
            _ => {
                Err(CommandError::InvalidCommand)
            }
        };

        match response {
            Ok(resp_response) => resp_response,
            Err(e) => serializer.serialize_error(e.to_string().as_str())
        }

    }

    fn match_channel_command(mut msg: Vec<String>, controller: MutexGuard<'_, ChannelController>, stream: &mut TcpStream, id: &String) -> Option<Vec<u8>> {
        let serializer = Serializer::new();
        let command = msg.remove(0);
        println!("Channel Command: {}", command);
        match command.as_str() {
            "ping"=> {
                Some(serializer.serialize_simple_string("Pong!"))
            },
            "subscribe" => {
                if subscribe(msg, controller, stream, id).is_err() {
                    return Some(serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()))
                };
                None
            }
            "unsubscribe" => {
                if unsubscribe(msg, controller, id).is_err() {
                    return Some(serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()))
                };
                None
            }
            "publish"=> {
                if publish_message(msg, controller).is_err() {
                    return Some(serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()))
                };
                None
            }
            _ => {
                Some(serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str()))
            },
        }
    }
}


// ESTOS MÉTODOS DESPUÉS SE REEMPLAZAN CON EL USO DEL PARSER
fn read_from_stream(mut stream: &TcpStream, buffer: &mut [u8; 1024]) -> usize {
    match stream.read(buffer) {

        Ok(value) => {value},
        Err(_) => {
            println!("Hubo un error al leer del socket.");
            usize::MIN
        }
    }
}

fn send_response(stream: &mut TcpStream, response: Vec<u8>) {
    /* let mut response = "Mensaje recibido!";
    if msg == "ping" {
        response = "pong!";
    } */

    if stream.write_all(&response/* .as_bytes() */).is_err() {
        println!("Error al enviar la respuesta.");
        return;
    }

    if stream.flush().is_err() {
        println!("Error al enviar la respuesta.")
    }
}

/*fn convert_to_string(buffer: &[u8; 1024], size: usize) -> String {
    String::from_utf8_lossy(&buffer[..size]).to_string()
}*/

