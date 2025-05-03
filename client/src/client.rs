use std::{io::{Read, Write}, net::TcpStream};


const SERVER_ADDR: &str = "127.0.0.1:7882";


pub struct Client {
    stream: TcpStream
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

        println!("Successfully connected to server in port 7881");
        Some(Client{ stream })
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
        self.stream.write_all(buffer.as_bytes())?;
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

