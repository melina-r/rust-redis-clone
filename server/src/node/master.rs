use std::{
    net::{Ipv4Addr},
    sync::{mpsc::Sender},
};

use uuid::Uuid;

use crate::{
    logs::{log_debug, log_info}, node::{cluster_info::ClusterInfoReference, redis_node::Node}
};

#[derive(Clone)]
pub struct Master {
    ip: Ipv4Addr,
    port: u16,
    id: Uuid,
}

impl Master {
    pub fn new(ip: Ipv4Addr, port: u16) -> Self {
        Master {
            ip,
            port,
            id: Uuid::from_u128(1),
        }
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

    pub fn connect_to_master(
        &self,
        cluster_info: ClusterInfoReference,
        log_channel: Sender<Vec<u8>>,
    ) {
        log_info!(log_channel, "Conectando al nodo maestro: {}", self.ip);

        let _ = Node::connect_to_master(cluster_info, log_channel.clone(), self.ip, self.port);
        log_debug!(log_channel, "Conexion al nodo maestro establecida.");
    }
}
