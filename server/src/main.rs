use std::env::args;

use server::Server;

mod commands;
mod node;
mod server;

fn main() {
    let args: Vec<String> = args().collect();
    let server = match Server::new(&args[1]) {
        Some(svr) => svr,
        None => return,
    };

    server.accept_clients();
}
