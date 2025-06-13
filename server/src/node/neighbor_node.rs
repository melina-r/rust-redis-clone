use std::{
    io::Write,
    net::{IpAddr, Ipv4Addr, TcpStream},
};

use chrono::Utc;
use cluster_protocol::node_header::NodeHeader;
use uuid::Uuid;

pub struct NeighborNode {
    id: Uuid,
    ip: IpAddr,
    port: u16,
    socket: TcpStream,
    assigned_hashslots: (u16, u16),
    last_ping_received: u64,
    last_ping_sent: u64,
    config_epoch: u64,
    pub master_id: Option<Uuid>,
    pub master_ip: Option<Ipv4Addr>,
    pub master_port: Option<u16>,
}

impl NeighborNode {
    pub fn new(
        id: Uuid,
        ip: IpAddr,
        port: u16,
        socket: TcpStream,
        assigned_hashslots: (u16, u16),
        last_ping_received: u64,
        last_ping_sent: u64,
        config_epoch: u64,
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
            last_ping_received,
            last_ping_sent,
            config_epoch,
            master_id,
            master_ip,
            master_port,
        }
    }

    pub fn get_addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    pub fn get_addr_for_moved(&self) -> String {
        match self.socket.peer_addr() {
            Ok(addr) => format!("{}:{}", addr.ip(), addr.port() - 10000),
            Err(_) => String::new(),
        }
    }

    pub fn get_id(&self) -> Uuid {
        self.id
    }

    pub fn get_last_ping_received(&self) -> u64 {
        self.last_ping_received
    }

    pub fn check_hashslots(&self, hashslot_position: u16) -> bool {
        hashslot_position >= self.assigned_hashslots.0
            && hashslot_position <= self.assigned_hashslots.1
    }

    pub fn send_message(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        println!(
            "Vamos a enviar un mensaje al: {}",
            self.socket.peer_addr().unwrap()
        );
        self.socket.write_all(bytes)
    }

    pub fn set_last_ping_received(&mut self, timestamp: u64) {
        self.last_ping_received = timestamp;
    }

    pub fn set_config_epoch(&mut self, epoch: u64) {
        self.config_epoch = epoch;
    }

    pub fn get_stream_clone(&self) -> std::io::Result<TcpStream> {
        self.socket.try_clone()
    }

    pub fn get_master_id(&self) -> Option<Uuid> {
        self.master_id
    }

    pub fn get_master_ip(&self) -> Option<IpAddr> {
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
            IpAddr::V4(ipv4_addr),
            port,
            stream_node,
            header.assigned_hashslots,
            Utc::now().timestamp_millis() as u64,
            Utc::now().timestamp_millis() as u64,
            header.config_epoch,
            header.master_id,
            header.master_ip,
            header.master_port,
        );

        Ok(neighbor)
    }
}
