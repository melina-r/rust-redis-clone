use std::{
    io::Write,
    net::TcpStream,
    sync::mpsc::{Receiver, Sender},
};

use uuid::Uuid;

use crate::logs::{log_debug, log_error, log_info};

pub struct Replica {
    node_id: Uuid,
    tx_channel: Sender<Vec<u8>>,
    logger: Sender<Vec<u8>>,
}

impl Replica {
    pub fn new(repl_addr: &str, repl_id: Uuid, logger: Sender<Vec<u8>>) -> Option<Replica> {
        let (tx_channel, rx_channel) = std::sync::mpsc::channel();

        let mut parts = repl_addr.split(':');
        let ip = match parts.next() {
            Some(ip) => ip,
            None => {
                log_error!(
                    logger,
                    "No se pudo obtener la IP de la replica: {}",
                    repl_addr
                );
                return None;
            }
        };
        let mut port: u16 = match parts.next() {
            Some(port_str) => match port_str.parse::<u16>() {
                Ok(p) => p,
                Err(_) => {
                    log_error!(
                        logger,
                        "No se pudo parsear el puerto de la replica: {}",
                        repl_addr
                    );
                    return None;
                }
            },
            None => {
                log_error!(
                    logger,
                    "No se pudo obtener el puerto de la replica: {}",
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
        if let Err(err) = self.tx_channel.send(command.to_vec()) {
            log_error!(self.logger, "Error al enviar el comando al channel: {}", err);
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "Failed to send command",
            )); // TODO: Mejorar el error
        }

        log_info!(self.logger, "Comando enviado a la replica");
        Ok(())
    }

    pub fn send_commands(addr: String, channel: Receiver<Vec<u8>>, logger: Sender<Vec<u8>>) {
        let logger_clone = logger.clone();
        let handler = std::thread::spawn(move || {
            log_debug!(logger, "Hilo de envio de comandos a la replica iniciado. ESPERAMOS 500 ms");
            std::thread::sleep(std::time::Duration::from_millis(10000));

            let mut stream = match TcpStream::connect(addr) {
                Ok(value) => value,
                Err(e) => {
                    log_error!(logger, "No se pudo conectar a la replica en SEND COMMANDS: {}", e);
                    return;
                }
            };

            let addr = match stream.peer_addr() {
                Ok(addr) => addr,
                Err(_e) => std::net::SocketAddr::from(([0, 0, 0, 0], 0)),
            };
            log_info!(logger, "Conectado a la replica en {}", addr);
            while let Ok(command) = channel.recv() {
                log_debug!(logger, "Recibido comando para enviar a la replica en SEND COMMANDS");
                if let Err(e) = stream.write_all(&command) {
                    log_error!(logger, "Error enviando comando a la replica: {}", e);
                    break;
                }
                log_info!(logger, "Comando enviado a la replica");
            }
        });
/*         if let Err(e) = handler.join() {
            log_error!(logger_clone, "Error al unir el hilo de envio de comandos a la replica: {:?}", e);
        } else {
            log_info!(logger_clone, "Hilo de envio de comandos a la replica finalizado.");
        } */
    }
}
