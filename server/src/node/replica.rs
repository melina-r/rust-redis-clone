use std::{
    io::Write,
    net::TcpStream,
    sync::mpsc::{Receiver, Sender},
};

use uuid::Uuid;

use crate::logs::{log_error, log_info};

pub struct Replica {
    node_id: Uuid,
    tx_channel: Sender<Vec<u8>>,
    logger: Sender<Vec<u8>>,
}

impl Replica {
    pub fn new(repl_addr: &str, repl_id: Uuid, logger: Sender<Vec<u8>>) -> Option<Replica> {
        let (tx_channel, rx_channel) = std::sync::mpsc::channel();
        let addr = repl_addr;
        let mut parts = addr.split(':');
        let ip = parts.next().unwrap_or("");
        let mut port: u16 = match parts.next().unwrap_or("").parse() {
            Ok(p) => p,
            Err(_) => {
                log_error!(
                    logger,
                    "No se pudo parsear el puerto de la replica: {}",
                    repl_addr
                );
                return None;
            }
        };

        port -= 9000;

        log_info!(
            logger,
            "Intentando conectarnos a la replica en {}:{}",
            ip,
            port
        );
        Replica::send_commands(format!("{}:{}", ip, port), rx_channel, logger.clone());
        Some(Replica {
            tx_channel,
            node_id: repl_id,
            logger,
        })
    }

    pub fn get_node_id(&self) -> uuid::Uuid {
        self.node_id
    }

    pub fn tx_command(&mut self, command: &[u8]) -> std::io::Result<()> {
        if self.tx_channel.send(command.to_vec()).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Failed to send command",
            )); // TODO: Mejorar el error
        }

        log_info!(self.logger, "Comando enviado a la replica");
        Ok(())
    }

    pub fn send_commands(addr: String, channel: Receiver<Vec<u8>>, logger: Sender<Vec<u8>>) {
        std::thread::spawn(move || {
            let mut stream = match TcpStream::connect(addr) {
                Ok(value) => value,
                Err(_) => return,
            };

            log_info!(
                logger,
                "Conectado a la replica en {}",
                stream.peer_addr().unwrap()
            );
            while let Ok(command) = channel.recv() {
                if let Err(e) = stream.write_all(&command) {
                    log_error!(logger, "Error enviando comando a la replica: {}", e);
                    break;
                }
                log_info!(logger, "Comando enviado a la replica");
            }
        });
    }
}
