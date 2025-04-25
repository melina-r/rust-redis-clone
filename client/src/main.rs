mod client;
use std::io::{self};
use client::{close_conection, conect_to_server, get_response, send_message};

fn main() {
    let mut stream = match conect_to_server() {
        Some(value) => value,
        None => return,
    };

    let mut input = String::new();
    println!("Escribe un mensaje para enviar al servidor. Escribe 'exit' para salir.");

    while input.trim() != "exit" {
        input.clear();
        io::stdin().read_line(&mut input).unwrap();

        let trimmed = input.trim();
        if trimmed == "exit" {
            println!("Saliendo...");
            break;
        }

        if send_message(&mut stream, trimmed).is_err() {
            println!("Error al enviar mensaje.");
            break;
        }

        let response = get_response(&mut stream);
        if response.is_empty() {
            break;
        }
        println!("{}", response);
    }

    close_conection(&mut stream);
    println!("Terminated.");
}
