use std::{
    io::Write,
    net::{Ipv4Addr, TcpStream, SocketAddr},
};

use chrono::Utc;
use cluster_protocol::node_header::NodeHeader;
use encrypted_connection::encryption::encrypt_message;
use uuid::Uuid;

pub struct NeighborNode {
    id: Uuid,
    ip: Ipv4Addr,
    port: u16,
    socket: Option<TcpStream>,
    assigned_hashslots: (u16, u16),
    last_msg_received: u64,
    last_ping_sent: u64,
    config_epoch: u64,
    link_state: bool,
    pub master_id: Option<Uuid>,
    pub master_ip: Option<Ipv4Addr>,
    pub master_port: Option<u16>,
}

impl NeighborNode {
    pub fn new(
        id: Uuid,
        ip: Ipv4Addr,
        port: u16,
        socket: Option<TcpStream>,
        assigned_hashslots: (u16, u16),
        last_msg_received: u64,
        last_ping_sent: u64,
        config_epoch: u64,
        link_state: bool,
        master_id: Option<Uuid>,
        master_ip: Option<Ipv4Addr>,
        master_port: Option<u16>,
    ) -> NeighborNode {
        NeighborNode {
            id,
            ip,
            port,
            socket,
            assigned_hashslots,
            last_msg_received,
            last_ping_sent,
            config_epoch,
            link_state,
            master_id,
            master_ip,
            master_port,
        }
    }

    pub fn get_addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    pub fn get_socket_addr(&self) -> SocketAddr {
        if let Some(socket) = &self.socket {
            match socket.peer_addr() {
                Ok(addr) => {
                    addr
                },
                Err(_) => SocketAddr::new(std::net::IpAddr::V4(self.ip), self.port),
            } 
        } else {
            SocketAddr::new(std::net::IpAddr::V4(self.ip), self.port)
        }
    }

    pub fn get_addr_for_moved(&self) -> String {
        format!("{}:{}", self.ip, self.port - 10000)
    }

    pub fn get_id(&self) -> Uuid {
        self.id
    }

    pub fn get_ip(&self) -> Ipv4Addr {
        self.ip
    }

    pub fn get_port(&self) -> u16 {
        self.port
    }

    pub fn get_last_msg_received(&self) -> u64 {
        self.last_msg_received
    }

    pub fn get_last_ping_sent(&self) -> u64 {
        self.last_ping_sent
    }
    
    pub fn get_link_state(&self) -> bool {
        self.link_state
    }

    pub fn get_config_epoch(&self) -> u64 {
        self.config_epoch
    }

    pub fn get_assigned_hashslots(&self) -> (u16, u16) {
        self.assigned_hashslots
    }

    pub fn check_hashslots(&self, hashslot_position: u16) -> bool {
        hashslot_position >= self.assigned_hashslots.0
            && hashslot_position <= self.assigned_hashslots.1
    }

    pub fn send_message(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(socket) = self.socket.as_mut() {
            let msg = encrypt_message(bytes)
                .unwrap_or_else(|_| {
                    println!("Error al encriptar el mensaje");
                    bytes.to_vec()
                });
            socket.write_all(&msg)
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "Socket is not connected",
            ))
        }
    }

    pub fn set_last_msg_received(&mut self, timestamp: u64) {
        self.last_msg_received = timestamp;
    }

    pub fn set_last_ping_sent(&mut self, timestamp: u64) {
        self.last_ping_sent = timestamp;
    }

    pub fn set_config_epoch(&mut self, epoch: u64) {
        self.config_epoch = epoch;
    }

    pub fn set_link_state(&mut self, state: bool) {
        self.link_state = state;
    }

    pub fn get_stream_clone(&self) -> std::io::Result<TcpStream> {
        if let Some(socket) = &self.socket {
            return socket.try_clone();
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "Socket is not connected",
        ))
    }

    pub fn get_master_id(&self) -> Option<Uuid> {
        self.master_id
    }

    pub fn get_master_ip(&self) -> Option<Ipv4Addr> {
        self.master_id.map(|_| self.ip)
    }

    pub fn get_master_addr(&self) -> String {
        match self.master_ip {
            Some(ip) => match self.master_port {
                Some(port) => format!("{}:{}", ip, port),
                None => ip.to_string(),
            },
            None => "".to_string(),
        }
    }

    pub fn from_header(
        header: &NodeHeader,
        ip: &str,
        port: u16,
        stream: &TcpStream,
    ) -> Result<NeighborNode, std::io::Error> {
        let ipv4_addr: Ipv4Addr = ip
            .parse()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let stream_node = stream.try_clone()?;
        let neighbor = NeighborNode::new(
            header.node_id,
            ipv4_addr,
            port,
            Some(stream_node),
            header.assigned_hashslots,
            Utc::now().timestamp_millis() as u64,
            Utc::now().timestamp_millis() as u64,
            header.config_epoch,
            header.state == 1, 
            header.master_id,
            header.master_ip,
            header.master_port,
        );

        Ok(neighbor)
    }

    pub fn update_from_header(&mut self, header: &NodeHeader) {
        self.id = header.node_id;
        self.assigned_hashslots = header.assigned_hashslots;
        if header.config_epoch > self.config_epoch {
            self.config_epoch = header.config_epoch;
        }
        self.link_state = header.state == 1; 
        self.master_id = header.master_id;
        self.master_ip = header.master_ip;
        self.master_port = header.master_port;
        self.last_msg_received = Utc::now().timestamp_millis() as u64;
    }

    pub fn string(&self) -> String {
        format!(
            "{} {} {}:{} {}-{} {} {} {}",
            self.master_id
                .map(|id| format!("REPLICA OF: {}", id))
                .unwrap_or_else(|| "MASTER".to_string()),
            self.id,
            self.ip,
            self.port,
            self.assigned_hashslots.0,
            self.assigned_hashslots.1,
            self.last_msg_received,
            self.last_ping_sent,
            self.config_epoch,
        )
    }
}
