use std::{io::Write, net::TcpStream, sync::mpsc::{Receiver, Sender}};

use uuid::Uuid;

pub struct Replica {
    node_id: Uuid,
    tx_channel: Sender<Vec<u8>>
}

impl Replica {
    pub fn new(repl_addr: &str, repl_id: Uuid) -> Option<Replica> {
        let (tx_channel, rx_channel) = std::sync::mpsc::channel();
        let addr = repl_addr;
        let mut parts = addr.split(':');
        let ip = parts.next().unwrap_or("");
        let mut port: u16 = match parts.next().unwrap_or("").parse() {
            Ok(p) => p,
            Err(_) => {
            eprintln!("Failed to parse port");
            return None;
            }
        };

        port -= 9000;

        println!("Vamos a intentar conectarnos a la replica en {}:{}", ip, port);
        Replica::send_commands(format!("{}:{}", ip, port), rx_channel);
        Some(Replica { tx_channel, node_id: repl_id })
    }
    
    pub fn get_node_id(&self) -> uuid::Uuid {
        self.node_id
    }

    pub fn tx_command(&mut self, command: &[u8]) -> std::io::Result<()> {
        if self.tx_channel.send(command.to_vec()).is_err() {
            return Err(std::io::Error::new(std::io::ErrorKind::Other, "Failed to send command")); // TODO: Mejorar el error
        }
        println!("Enviamos el comando al channel");
        Ok(())
    }

    pub fn send_commands(addr: String, channel: Receiver<Vec<u8>>) {
        std::thread::spawn(move || {
            let mut stream = match TcpStream::connect(addr) {
                Ok(value) => value,
                Err(_) => return
            };
            println!("Enviando comandos a la replica en: {}", stream.peer_addr().unwrap());
            while let Ok(command) = channel.recv() {
                if let Err(e) = stream.write_all(&command) {
                    eprintln!("Error sending command: {}", e);
                    break; 
                }
                println!("Enviamos el comando");
            }
        });
    }
}