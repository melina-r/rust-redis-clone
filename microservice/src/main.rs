use client::client::Client;
use microservice::microservice::Microservice;
use std::{thread, time};

fn main() {
    let mut microservice = match Microservice::new() {
        Ok(m) => m,
        Err(e) => {
            println!("No se pudo crear el microservicio: {}", e);
            return;
        }
    };

    loop { //TODO: sacar este loop, me sirvio por ahora pero no me gusta jaja, es por un error que me tiraba al leer del socket
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    println!("Return microservicio");
    return;
}
