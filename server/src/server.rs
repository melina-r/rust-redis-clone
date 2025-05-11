use std::{
    io::{Read, Write}, net::{Shutdown, TcpListener, TcpStream}, thread::{self}
};
use protocol::parser::Parser;
use protocol::resp_value::RespValue;
use protocol::serializer::Serializer;
use crate::node::node::Node;
use crate::commands::list::ListCommands;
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
                                    let msg = data.join(" ");
                                    println!("Mensaje recibido: {}", msg);
                                    bytes_read = br; 
                                    
                                    let response = serializer.serialize_simple_string("OK"); //TODO: aca la respuesta depende del comando al que se llamo
            
                                    send_response(&mut stream, response);
                                    bytes_read = read_from_stream(&mut stream, &mut buffer);
                                  
                                  if let Ok(mut node) = node.lock() {
                                      Server::match_command(&mut *node, &msg);
                                  }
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

    fn match_command(node: &mut Node, msg: &String) {
        let command = msg;
        match command.as_str() {
            "ping"=> {
                println!("Pong!");
            },
            "lpush" | "rpush" | "lpop" | "rpop" | "lset" | "lindex" | "linsert" | "ltrim" | "llen" | "lmove" | "lrem" | "lrange" => {
                println!("List Command: {}", command);
                Server::list_match_command(node, command);
            }
            _ => {
                println!("Comando no encontrado.");
            },
        }
    }

    fn list_match_command(node: &mut Node, command: &str) {
        let list_commands = ListCommands::new();
        match command {
            "lpush" => {
                println!("Lpush Command!");
                let _ = list_commands.lpush(node, Vec::new());
            },
            "rpush" => {
                println!("Rpush Command!");
                let _ = list_commands.rpush(node, Vec::new());
            },
            "lpop" => {
                println!("Lpop Command!");
                let _ = list_commands.lpop(node, Vec::new());
            },
            "rpop" => {
                println!("Rpop Command!");
                let _ = list_commands.rpop(node, Vec::new());
            },
            "lset" => {
                println!("Lset Command!");
                let _ = list_commands.lset(node, Vec::new());
            },
            "lindex" => {
                println!("Lindex Command!");
                let _ = list_commands.lindex(node, Vec::new());
            },
            "linsert" => {
                println!("Linsert Command!");
                let _ = list_commands.linsert(node, Vec::new());
            },
            "ltrim" => {
                println!("Ltrim Command!");
                let _ = list_commands.ltrim(node, Vec::new());
            },
            "llen" => {
                println!("Llen Command!");
                let _ = list_commands.llen(node, Vec::new());
            },
            "lmove" => {
                println!("Lmove Command!");
                let _ = list_commands.lmove(node, Vec::new());
            },
            "lrem" => {
                println!("Lrem Command!");
                let _ = list_commands.lrem(node, Vec::new());
            },
            "lrange" => {
                println!("Lrange Command!");
                let _ = list_commands.lrange(node, Vec::new());
            },
            _ => {
                println!("Comando no encontrado.");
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

fn convert_to_string(buffer: &[u8; 1024], size: usize) -> String {
    String::from_utf8_lossy(&buffer[..size]).to_string()
}

