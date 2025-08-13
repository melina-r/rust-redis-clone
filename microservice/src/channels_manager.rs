


use client::client::Client;

use protocol::resp_value::RespValue;
use std::io::Read;
use std::net::Shutdown;
use std::sync::mpsc::{Sender, Receiver};
use std::thread::{self, sleep};

use crate::{log_error, log_info};
use crate::logs::logger::{self, Logger};

pub struct ChannelsManager {
    pub client: Client,
    subscribed_channels: Vec<String>,
    pub cluster_ips: Vec<String>,
    agent_sender: Sender<Vec<u8>>,
    current_ip: String,
    logger: Sender<Vec<u8>>,
    intra: bool
}

impl ChannelsManager {

    pub fn new(cluster_ips: Vec<String>, logger: Sender<Vec<u8>>, intra: bool) -> Result<(ChannelsManager, Receiver<Vec<u8>>), String> {
        let address = cluster_ips.first()
            .ok_or("No se proporcionaron IPs de nodos del cluster")?
            .to_string(); //TODO: obtener aleatoriamente

        log_info!(logger, "CHANNELS MANAGER - conectado a {}", address);
        //let client = Client::new(&address).ok_or("Fallo conexion a canales")?; //TODO: cambiar
        let client = connect_first(cluster_ips.clone(), logger.clone())?;

        let (agent_sender, agent_receiver) = std::sync::mpsc::channel();

        let mut channels_manager = ChannelsManager {
            client,
            subscribed_channels: Vec::new(),
            cluster_ips,
            agent_sender,
            current_ip: address,
            logger,
            intra
        };

        channels_manager.start_listening_to_channels()?;

        Ok((channels_manager, agent_receiver))
    }

    pub fn reconnect_channels(&mut self) -> Result<(), String> {
        log_info!(self.logger, "CHANNELS MANAGER - Se intentará reconectar a los nodos con IPs: {:?}", self.cluster_ips);
        let cluster_ips = self.cluster_ips.clone();

        for ip in cluster_ips {
            log_info!(self.logger, "CHANNELS MANAGER - Intentando reconectar a {}", ip);
            match Client::new(&ip) {
                Some(client) => {
                    log_info!(self.logger, "CHANNELS MANAGER - Conexión establecida con {}", ip);
                    self.client = client;
                    self.subscribe_to_saved_channels()?;
                    match self.start_listening_to_channels() {
                        Ok(_) => log_info!(self.logger, "CHANNELS MANAGER - Reconectado a canales en {}", ip),
                        Err(e) => {
                            log_error!(self.logger, "CHANNELS MANAGER - Error al iniciar escucha de canales en {}: {}", ip, e);
                            continue; // Intentar con el siguiente IP
                        }
                    }
                    return Ok(());
                }
                None => {
                    log_error!(self.logger, "CHANNELS MANAGER - Error al reconectar a {}: No se pudo crear el cliente", ip);
                }
            }
        }
        log_error!(self.logger, "CHANNELS MANAGER - No se pudo reconectar a ningún canal");
        Err("No se pudo reconectar a ningún canal".to_string())
    }

    fn start_listening_to_channels(&mut self) -> Result<(), String> {
        //esta es la funcion propia de RedisRouter que se encarga de escuchar los canales
        let sender = self.agent_sender.clone();
        let mut stream = self.get_channels_stream(); // Obtenés el stream del Client
        let logger_ref = self.logger.clone();

        let cluster_ips = get_cluster_ips(&mut self.client, self.logger.clone(), self.intra)
            .map_err(|e| format!("Error al obtener IPs del cluster: {}", e))?;
        self.cluster_ips = cluster_ips;

        thread::spawn(move || {
            log_info!(logger_ref, "CHANNELS MANAGER - Thread de escucha de canales iniciado");
            loop {
                let mut data = [0; 2048];
                match stream.read(&mut data) {
                    Ok(0) => {
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                        let _ = sender.send(vec![]); // Enviar un mensaje vacío para indicar cierre
                        break;
                    }
                    Ok(value) => {
                        let _ = sender.send(data[..value].to_vec());
                    }
                    Err(e) => {
                        log_error!(logger_ref, "CHANNELS MANAGER - Error al leer del stream: {}", e);
                        let _ = sender.send(vec![]); // Enviar un mensaje vacío para indicar error
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    fn subscribe_to_saved_channels(&mut self) -> Result<(), String> {
        let subscribed_channels = self.subscribed_channels.clone();
        for channel in subscribed_channels {
            match self.subscribe_to_channel(&channel, false) {
                Ok(_) => log_info!(self.logger, "CHANNELS MANAGER - Suscrito al canal: {}", channel),
                Err(e) => log_error!(self.logger, "CHANNELS MANAGER - Error al suscribirse al canal {}: {}", channel, e),
            }
        }
        Ok(())
    }

    pub fn subscribe_to_channel(&mut self, channel: &str, save_channel: bool) -> Result<RespValue, String> {
        let subscribe = format!("subscribe {}", channel);
        log_info!(self.logger, "CHANNELS MANAGER - {}", subscribe);
        if save_channel {
            self.subscribed_channels.push(channel.to_string());
        }
        send_message(&mut self.client, &format!("subscribe {}", channel), self.logger.clone())
    }

    pub fn subscribe_to_channel_without_response(&mut self, channel: &str, save_channel: bool) -> Result<(), String> {
        let subscribe = format!("subscribe {}", channel);
        log_info!(self.logger, "CHANNELS MANAGER - {}", subscribe);
        if save_channel {
            self.subscribed_channels.push(channel.to_string());
        }
        send_message_without_response(&mut self.client, &format!("subscribe {}", channel), self.logger.clone())
    }

    pub fn set_cluster_ips(&mut self, cluster_ips: Vec<String>) {
        self.cluster_ips = cluster_ips;
    }

    pub fn get_channels_stream(&mut self) -> std::net::TcpStream {
        self.client
            .stream
            .try_clone()
            .expect("Error al clonar el stream de canales")

        //TODO: sacar ese expect
    }

    pub fn publish_to_channel(
        &mut self,
        channel: &str,
        message: &str,
    ) -> Result<RespValue, String> {
        let to_print = format!("publish {} {}", channel, message);
        log_info!(self.logger, "CHANNELS MANAGER - {}", to_print);
        send_message(
            &mut self.client,
            &format!("publish {} {}", channel, message),
            self.logger.clone()
        )
    }

    pub fn publish_to_channel_without_response(
        &mut self,
        channel: &str,
        message: &str,
    ) -> Result<(), String> {
        let to_print = format!("publish {} {}", channel, message);
        log_info!(self.logger, "{}", to_print);
        send_message_without_response(
            &mut self.client,
            &format!("publish {} {}", channel, message),
            self.logger.clone()
        )
    }

}

fn send_message(client: &mut Client, message: &str, logger: Sender<Vec<u8>>) -> Result<RespValue, String> {
    // Enviar el mensaje
    log_info!(logger, "Enviando mensaje con respuesta: {}", message);
    client
        .send_message(message)
        .map_err(|e| format!("Error al enviar mensaje: {}", e))?;

    // Leer la respuesta
    match Client::get_response_resp_value(&mut client.stream) {
        Ok(Some(resp)) => Ok(resp),
        Ok(None) => Err("Conexión cerrada".to_string()),
        Err(e) => Err(format!("Error al obtener respuesta: {:?}", e)),
    }
}

fn send_message_without_response(client: &mut Client, message: &str, logger: Sender<Vec<u8>>) -> Result<(), String> {
    // Enviar el mensaje
    log_info!(logger, "Enviando mensaje: {}", message);
    client
        .send_message(message)
        .map_err(|e| format!("Error al enviar mensaje: {}", e))?;
    Ok(())
}

fn get_cluster_ips(client: &mut Client, logger: Sender<Vec<u8>>, intra: bool) -> Result<Vec<String>, String> {
    log_info!(logger, "Obteniendo IPs del clúster");
    let logger_clone = logger.clone();
    match send_message(client, "neighbors", logger) {
        Ok(RespValue::Array(Some(items))) => {
            Ok(items
                .iter()
                .filter_map(|item| {
                    match item {
                        RespValue::BulkString(Some(s)) => {
                            log_info!(logger_clone, "Procesando neighbor: {}", s);
                            let parts: Vec<&str> = s.split_whitespace().collect();
                            if let Some(addr_str) = parts.get(4) {
                                let addr_parts: Vec<&str> = addr_str.split(':').collect();
                                if addr_parts.len() == 2 {
                                    let ip = if intra {
                                        addr_parts[0].to_string()
                                    } else {
                                        "127.0.0.1".to_string() //TODO: revisar
                                    };

                                    if let Ok(cluster_port) = addr_parts[1].parse::<u16>() {
                                        let client_port = cluster_port.saturating_sub(10000); // evita overflow
                                        log_info!(logger_clone, "IP obtenida: {}, Puerto cliente: {}", ip, client_port);
                                        return Some(format!("{}:{}", ip, client_port));
                                    }
                                }
                            }
                            None
                        }
                        _ => None,
                    }
                })
                .collect())
        }
        Ok(_) => Err("Respuesta inesperada al obtener neighbors".to_string()),
        Err(e) => Err(e),
    }
}

fn connect_first(addresses: Vec<String>, logger: Sender<Vec<u8>>) -> Result<Client, String> {
    if addresses.is_empty() {
        return Err("Lista de direcciones vacía".into());
    }

    let mut errors = Vec::new();

    for addr in addresses {
        log_info!(logger, "CHANNELS MANAGER - Intentando conectar a {}", addr);
        match Client::new(addr.as_str()) {
            Some(client) => {
                return Ok(client);
            }
            None => {
                errors.push(format!("{addr}: No se pudo crear el cliente"));
            }
        }
    }

    Err(format!(
        "No se logró conexión con ningún nodo. Errores: {}",
        errors.join(" | ")
    ))
}