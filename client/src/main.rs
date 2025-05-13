mod client;
use std::io::{self};
use client::Client;

fn main() {
    let mut client = match Client::new() {
        Some(clt) => clt,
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

        if client.send_message(trimmed).is_err() {
            println!("Error al enviar mensaje.");
            break;
        }

        let response = client.get_response();
        if response.is_empty() {
            break;
        }
        println!("{}", response);
    }

    client.end_conection();
    println!("Terminated.");
}
