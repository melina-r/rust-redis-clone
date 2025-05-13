mod client;
use std::io::{self};
use client::Client;

fn main() {
    let mut client = match Client::new() {
        Some(clt) => clt,
        None => return,
    };


    let mut input = String::new();
    println!("Bienvenido al programa! Ingrese 'comandos' para utilizar la línea de comandos o 'channels' para gestionar canales.");

    while input.trim() != "exit" {
        input.clear();
        match io::stdin().read_line(&mut input) {
            Ok(value) => value,
            Err(_) => return
        };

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
