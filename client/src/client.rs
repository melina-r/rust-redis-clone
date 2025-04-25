use std::{io::{Read, Write}, net::TcpStream};


const SERVER_ADDR: &str = "127.0.0.1:7882";

pub fn conect_to_server() -> Option<TcpStream> {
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
    Some(stream)
}

pub fn close_conection(stream: &mut TcpStream) {
    match stream.shutdown(std::net::Shutdown::Both) {
        Ok(_) => {
            println!("Conexión cerrada exitosamente.")
        },
        Err(_) => {
            println!("Error al cerrar la conexión.")
        }
    }
}

pub fn send_message(stream: &mut TcpStream, buffer: &str) -> Result<(), std::io::Error> {
    stream.write_all(buffer.as_bytes())?;
    Ok(())
}

pub fn get_response(stream: &mut TcpStream) -> String {
    let mut data = [0; 1024]; 
    match stream.read(&mut data) {
        Ok(value) => {
            String::from_utf8_lossy(&data[..value]).to_string()
        },
        Err(_) => {
            println!("Hubo un error al leer del socket.");
            let _ = stream.shutdown(std::net::Shutdown::Both);
            String::new()
        }
    }
}