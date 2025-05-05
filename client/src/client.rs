use std::{io::{Read, Write}, net::TcpStream};

use protocol::serializer::Serializer;


const SERVER_ADDR: &str = "127.0.0.1:7882";


pub struct Client {
    stream: TcpStream,
    serializer: Serializer
}

impl Client {
    pub fn new() -> Option<Client> {
        let stream = match TcpStream::connect(SERVER_ADDR) {
            Ok(value) => {
                value
            },
            Err(e) => {
                println!("Failed to connect: {}", e);
                return None;
            }
        };

        let serializer = Serializer::new();

        println!("Successfully connected to server in port 7881");
        Some(Client{ stream, serializer })
    }

    pub fn end_conection(&self) {
        match self.stream.shutdown(std::net::Shutdown::Both) {
            Ok(_) => {
                println!("Conexión cerrada exitosamente.")
            },
            Err(_) => {
                println!("Error al cerrar la conexión.")
            }
        }
    }

    pub fn send_message(&mut self, buffer: &str) -> Result<(), std::io::Error> {
        //self.stream.write_all(buffer.as_bytes())?;

        //TODO: esto separa por espacios, pero habria que ver que hacer en caso de que se tenga que mandar justamente algo con espacios
        let data: Vec<String> = buffer
            .split_whitespace()
            .map(str::to_string)
            .collect();

        let req_bytes = self.serializer.serialize_bulk_strings_array(&data);

        //let to_send = buffer.replace("\\r\\n", "\r\n");
        self.stream.write_all(&req_bytes)?;
        Ok(())
    }

    pub fn get_response(&mut self) -> String {
        let mut data = [0; 1024]; 
        match self.stream.read(&mut data) {
            Ok(value) => {
                String::from_utf8_lossy(&data[..value]).to_string()
            },
            Err(_) => {
                println!("Hubo un error al leer del socket.");
                let _ = self.stream.shutdown(std::net::Shutdown::Both);
                String::new()
            }
        }
    }
}

