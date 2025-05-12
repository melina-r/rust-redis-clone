use server::Server;

mod server;
mod node;
mod commands;

fn main() {
    let server = match Server::new() {
        Some(svr) => svr,
        None => return
    };
    
    server.accept_clients();
}

