use std::env::args;

use server_struct::Server;

mod commands;
mod config;
mod node;
mod logs;
mod server_struct;

fn main() {
    // cargo run <config_file> replicaof=NO_ONE
    // cargo run <config_file> replicaof=127.0.0.1:8080
    let args: Vec<String> = args().collect();
    let mut replication: Option<&str> = None;
    if args.len() > 2 {
        replication = args[2].split("=").last(); 
    }
    
    let server = match Server::new(&args[1], replication) {
        Some(svr) => svr,
        None => return,
    };
    
    server.accept_clients();
}
