use std::env::args;

use server::Server;

mod commands;
mod config;
mod logs;
mod node;
mod server;

fn main() {
    // cargo run <config_file> replicaof=NO_ONE
    // cargo run <config_file> replicaof=127.0.0.1:8080
    let args: Vec<String> = args().collect();
    println!("Args: {:?}", args);
    let mut replication: Option<&str> = None;
    if args.len() > 2 {
        replication = args[2].split("=").last();
    }

    let server = match Server::new(&args[1], replication) {
        Some(svr) => svr,
        None => return,
    };

    server.accept_clients();
    println!("Llegando al final del main, el servidor se ha detenido.");
}
