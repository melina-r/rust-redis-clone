use std::{
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc::Sender},
};

use uuid::Uuid;

use crate::{
    logs::{log_debug, log_error, log_info},
    node::redis_node::Node,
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
            id: Uuid::new_v4(),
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

    pub fn start_replication(
        &self,
        self_ip: Ipv4Addr,
        self_port: u16,
        node: Arc<Mutex<Node>>,
        log_channel: Sender<Vec<u8>>,
    ) -> Option<TcpStream> {
        log_info!(log_channel, "Conectando al nodo maestro: {}", self.ip);

        let mut node_ref = match node.lock() {
            Ok(node) => node,
            Err(_) => {
                log_error!(
                    log_channel,
                    "No se pudo bloquear el nodo para la replicacion."
                );
                return None;
            }
        };
        let _ = Node::connect_to_master(&mut node_ref, self.ip, self.port);
        log_debug!(log_channel, "Conexion al nodo maestro establecida.");

        let port_replication = self_port + 1000;
        log_debug!(log_channel, "Estamos por hacer bind al puerto de replicacion: {}", port_replication);
        let stream = match TcpListener::bind((self_ip, port_replication)) {
            Ok(stream) => {
                log_info!(
                    log_channel,
                    "Escuchando comandos del master en el puerto de replicacion: {}:{}",
                    self_ip,
                    port_replication
                );
                stream
            }
            Err(_) => {
                log_error!(log_channel, "No se pudo levantar el puerto de replicacion.");
                return None;
            }
        };

        if let Some(master_stream) = stream.incoming().next() {
            log_info!(
                log_channel,
                "Conexion establecida con el nodo maestro: {}",
                self.get_addr()
            );

            let master_stream = match master_stream {
                Ok(stream) => stream,
                Err(_) => {
                    log_error!(log_channel, "Error al aceptar la conexion del nodo maestro.");
                    return None;
                }
            };

            log_debug!(log_channel, "Pudimos conectar al nodo master al final de start_replication.");
            Some(master_stream)
        } else {
            log_error!(log_channel, "No se pudo establecer la conexion con el nodo maestro.");
            None
        }
    }
}
