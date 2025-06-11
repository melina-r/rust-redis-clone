use std::{io::Write, net::TcpStream};

use uuid::Uuid;


pub struct NeighborNode{
    id: Uuid,
    socket: TcpStream,
    assigned_haslots: (u16, u16),
    last_ping_received: u64,
    last_ping_sent: u64,
    config_epoch: u64
}

impl NeighborNode {
    pub fn new(id: Uuid, socket: TcpStream, assigned_haslots: (u16, u16), last_ping_received: u64, last_ping_sent: u64, config_epoch: u64) -> NeighborNode {
        NeighborNode { id, socket, assigned_haslots, last_ping_received, last_ping_sent, config_epoch }
    }

    pub fn get_addr(&self) -> String {
        match self.socket.peer_addr() {
            Ok(addr) => format!("{}:{}", addr.ip(), addr.port()),
            Err(_) => String::new()
        }
    }

    pub fn get_id(&self) -> Uuid {
        self.id
    }

    pub fn get_last_ping_received(&self) -> u64 {
        self.last_ping_received
    }

    pub fn send_mesage(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.socket.write_all(bytes)
    }

    pub fn set_last_ping_received(&mut self, timestamp: u64) {
        self.last_ping_received = timestamp;
    }

    pub fn set_config_epoch(&mut self, epoch: u64) {
        self.config_epoch = epoch;
    }
}
