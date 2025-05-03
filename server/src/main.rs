use server::Server;

mod server;


fn main() {
    let server = match Server::new() {
        Some(svr) => svr,
        None => return
    };
    
    server.accept_clients();
}

