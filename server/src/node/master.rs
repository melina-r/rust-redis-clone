use std::net::Ipv4Addr;

use uuid::Uuid;

pub struct Master {
    ip: Ipv4Addr,
    port: u16,
    id: Uuid,
}

impl Master {
    pub fn new(ip: Ipv4Addr, port: u16, id: Uuid) -> Self {
        Master { ip, port, id }
    }

    pub fn get_ip(&self) -> Ipv4Addr {
        self.ip
    }

    pub fn get_port(&self) -> u16 {
        self.port
    }

    pub fn get_id(&self) -> Uuid {
        self.id
    }

    pub fn get_addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    pub fn set_ip(&mut self, ip: Ipv4Addr) {
        self.ip = ip;
    }

    pub fn set_port(&mut self, port: u16) {
        self.port = port;
    }

    pub fn set_id(&mut self, id: Uuid) {
        self.id = id;
    }
}
