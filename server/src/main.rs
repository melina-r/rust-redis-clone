use server::{accept_clients, open_server};

mod server;


fn main() {
    let listener = match open_server() {
        Some(value) => value,
        None => return
    }; 

    accept_clients(listener);
}

