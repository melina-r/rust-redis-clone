use std::{
    io::prelude::*,
    net::{Shutdown, TcpListener, TcpStream},
    thread
};

const SERVER_ADDR: &str = "127.0.0.1:7882";

pub fn open_server() -> Option<TcpListener>{
    match TcpListener::bind(SERVER_ADDR) {
        Ok(listener) => {
            println!("Server conectado. Esperando conexiones...");
            Some(listener)
        },
        Err(_) => {
            println!("Hubo un error al levantar el servidor.");
            None
        } 
    }
}

pub fn accept_clients(listener: TcpListener) {
    let mut children = vec![];

    for stream in listener.incoming() {
        let stream = match stream {
            Ok(val) => val,
            Err(_) => {
                println!("Hubo un error al aceptar la conexión.");
                return;
            } 
        };

        println!("Conexión establecida!");
        children.push(thread::spawn(move || {
            handle_connection(stream);
        }));
    }

    for child in children {
        if child.join().is_err() {
            println!("Hubo un error al hacer join del hilo.");
        };
    }
}

fn read_from_stream(stream: &mut TcpStream, buffer: &mut [u8; 1024]) -> usize {
    match stream.read(buffer) {
        Ok(value) => {value},
        Err(_) => {
            println!("Hubo un error al leer del socket.");
            usize::MIN
        }
    }
}

fn send_response(stream: &mut TcpStream, msg: String) {
    let mut response = "Mensaje recibido!";
    if msg == "ping" {
        response = "pong!";
    }

    if stream.write_all(response.as_bytes()).is_err() {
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

fn handle_connection(mut stream: TcpStream) {
    let mut buffer = [0; 1024];
    let mut bytes_read = read_from_stream(&mut stream, &mut buffer);
    while bytes_read != 0 {
        let msg = convert_to_string(&buffer, bytes_read);
        println!("Mensaje recibido: {}", msg);
        
        send_response(&mut stream, msg);

        bytes_read = read_from_stream(&mut stream, &mut buffer)
    }

    let _ = stream.shutdown(Shutdown::Both);
}


