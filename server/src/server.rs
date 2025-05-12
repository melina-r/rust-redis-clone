use std::{
    io::{Read, Write}, net::{Shutdown, TcpListener, TcpStream}, thread::{self}
};
use protocol::parser::Parser;
use protocol::resp_value::RespValue;
use protocol::serializer::Serializer;
use crate::{commands::string::string::*, node::node::Node};
use crate::commands::list::ListCommands;
use crate::commands::set::set::*;
use crate::commands::errors::CommandError;
use std::sync::{Arc, Mutex};

const SERVER_ADDR: &str = "127.0.0.1:7882";

pub struct Server {
    listener: TcpListener,
    node: Arc<Mutex<Node>>,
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

        Some(Server{ 
            listener, 
            node: Arc::new(Mutex::new(Node::new())),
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

    fn handle_connection(&self, mut stream: TcpStream) {
        let node = Arc::clone(&self.node); // Clonar la referencia compartida
        let client_thread = thread::spawn(move || {
            let mut parser = Parser::new();
            let serializer: Serializer = Serializer::new();
            let mut buffer = [0; 1024];
            let mut bytes_read = read_from_stream(&mut stream, &mut buffer);
            while bytes_read != 0 {
                match parser.parse(&buffer) {
                    Ok((parse_result, br)) => {

                       let msg_parsed = parse_result;

                        match msg_parsed {
                            RespValue::Array(Some(items)) => {
                                let mut data = Vec::<String>::with_capacity(items.len());
                                for v in items {
                                    match v {
                                        RespValue::BulkString(Some(s)) => data.push(s),
                                        _ => {
                                            // formato inválido
                                            let e = serializer.serialize_error("El Redis Server debe recibir un array de bulk strings");
                                            let _ = stream.write_all(&e);
                                            return;
                                        }
                                    }
                                }
                                let msg = data.join(" ");
                                println!("Mensaje recibido: {}", msg);
                                bytes_read = br; 
                                
                                //let response = serializer.serialize_simple_string("OK"); //TODO: aca la respuesta depende del comando al que se llamo
        
                                
                                if let Ok(mut node) = node.lock() {
                                    let response = Server::match_command(&mut *node, data);
                                    //println!("{}", String::from_utf8_lossy(&response));
                                    send_response(&mut stream, response);
                                    bytes_read = read_from_stream(&mut stream, &mut buffer);
                                }
                            },
                            _ => {
                                let e = serializer.serialize_error("El Redis Server debe recibir un array de bulk strings");
                                let _ = stream.write_all(&e);
                                return;
                            }
                        }
                    },
                    Err(err) => {
                        let err_msg = err.to_string();
                        let resp_bytes = serializer.serialize_error(&err_msg);
                        send_response(&mut stream, resp_bytes);
                        bytes_read = read_from_stream(&mut stream, &mut buffer);
                    }
                }
            }
    
            let _ = stream.shutdown(Shutdown::Both);
        });
    
        let _ = client_thread.join();
    }

    fn match_command(node: &mut Node, mut msg: Vec<String>) -> Vec<u8> {
        let serializer = Serializer::new();
        let command = msg.remove(0);
        match command.as_str() {
            "ping"=> {
                return serializer.serialize_simple_string("Pong!");
            },
            "lpush" | "rpush" | "lpop" | "rpop" | "lset" | "lindex" | "linsert" | "ltrim" | "llen" | "lmove" | "lrem" | "lrange" => {
                println!("List Command: {}", command);
                return Server::list_match_command(node, command.as_str(), msg);
            }
            "sadd" | "scard" | "sdiff" | "sinter" | "sismember" | "smembers" | "smove" | "spop" | "srem" | "sunion" => {
                println!("Set Command: {}", command);
                return Server::set_match_command(node, command.as_str(), msg);
            }
            "append" | "get" | "getdel" | "getrange" | "getset" | "set" | "strlen" | "mget" | "mset" | "incr" | "decr"=> {
                println!("String Command: {}", command);
                return Server::string_match_command(node, command.as_str(), msg);
            }
            _ => {
                return serializer.serialize_error(CommandError::InvalidCommand.to_string().as_str());
            },
        }
    }

    fn list_match_command(node: &mut Node, command: &str, args: Vec<String>) -> Vec<u8> {
        let list_commands = ListCommands::new();
        let serializer = Serializer::new();
        let response = match command {
            "lpush" => {
                println!("Lpush Command!");
                list_commands.lpush(node, args)
            },
            "rpush" => {
                println!("Rpush Command!");
                list_commands.rpush(node, args)
            },
            "lpop" => {
                println!("Lpop Command!");
                list_commands.lpop(node, args)
            },
            "rpop" => {
                println!("Rpop Command!");
                list_commands.rpop(node, args)
            },
            "lset" => {
                println!("Lset Command!");
                list_commands.lset(node, args)
            },
            "lindex" => {
                println!("Lindex Command!");
                list_commands.lindex(node, args)
            },
            "linsert" => {
                println!("Linsert Command!");
                list_commands.linsert(node, args)
            },
            "ltrim" => {
                println!("Ltrim Command!");
                list_commands.ltrim(node, args)
            },
            "llen" => {
                println!("Llen Command!");
                list_commands.llen(node, args)
            },
            "lmove" => {
                println!("Lmove Command!");
                list_commands.lmove(node, args)
            },
            "lrem" => {
                println!("Lrem Command!");
                list_commands.lrem(node, args)
            },
            "lrange" => {
                println!("Lrange Command!");
                list_commands.lrange(node, args)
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

