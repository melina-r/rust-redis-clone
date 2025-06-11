use std::{io::Write, net::TcpStream, sync::mpsc::{Receiver, Sender}};

use uuid::Uuid;

use crate::node::neighbor_node::NeighborNode;


pub struct Replica {
    node_id: Uuid,
    tx_channel: Sender<Vec<u8>>
}

impl Replica {
    pub fn new(node_info: &NeighborNode) -> Option<Replica> {
        let (tx_channel, rx_channel) = std::sync::mpsc::channel();
        let addr = node_info.get_addr();
        let mut parts = addr.split(':');
        let ip = parts.next().unwrap_or("");
        let mut port: u16 = match parts.next().unwrap_or("").parse() {
            Ok(p) => p,
            Err(_) => {
            eprintln!("Failed to parse port");
            return None;
            }
        };

        port -= 10000;

        println!("Vamos a intentar conectarnos a la replica en {}:{}", ip, port);
        Replica::send_commands(format!("{}:{}", ip, port), rx_channel);
        Some(Replica { tx_channel, node_id: node_info.get_id() })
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