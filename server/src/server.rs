use std::{
    io::{Read, Write}, net::{Shutdown, TcpListener, TcpStream}, thread::{self}
};
use protocol::parser::Parser;
use protocol::resp_value::RespValue;
use protocol::serializer::Serializer;

const SERVER_ADDR: &str = "127.0.0.1:7882";

pub struct Server {
    listener: TcpListener,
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

        Some(Server{ listener })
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
        let client_thread = thread::spawn(move || {
            let mut parser = Parser::new();
            let mut serializer: Serializer = Serializer::new();
            let mut buffer = [0; 1024];
            let mut bytes_read = read_from_stream(&mut stream, &mut buffer);
            while bytes_read != 0 {
                let msg_parsed;// = convert_to_string(&buffer, bytes_read);
                //let msg_parsed = parser.parse(&buffer);

                match parser.parse(&buffer) {
                    Ok((parse_result, br)) => {
                        msg_parsed = parse_result;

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
                        bytes_read = read_from_stream(&mut stream, &mut buffer)
                    }
                }

        
            }
        
            let _ = stream.shutdown(Shutdown::Both);
        });

        let _ = client_thread.join();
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


