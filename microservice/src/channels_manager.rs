use client::client::Client;

use protocol::resp_value::RespValue;
use std::io::Read;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self};

use crate::{log_error, log_info};

pub struct ChannelsManager {
    pub client: Client,
    subscribed_channels: Vec<String>,
    pub cluster_ips: Vec<String>,
    agent_sender: Sender<Vec<u8>>,
    logger: Sender<Vec<u8>>,
}

impl ChannelsManager {
    pub fn new(
        cluster_ips: Vec<String>,
        logger: Sender<Vec<u8>>,
    ) -> Result<(ChannelsManager, Receiver<Vec<u8>>), String> {
        let address = cluster_ips
            .first()
            .ok_or("No se proporcionaron IPs de nodos del cluster")?
            .to_string(); //TODO: obtener aleatoriamente

        log_info!(logger, "Channels_manager conectado a {}", address);
        let client = Client::new(&address).ok_or("Fallo conexion a canales")?; //TODO: cambiar

        let (agent_sender, agent_receiver) = std::sync::mpsc::channel();

        let mut channels_manager = ChannelsManager {
            client,
            subscribed_channels: Vec::new(),
            cluster_ips,
            agent_sender,
            logger,
        };

        channels_manager.start_listening_to_channels()?;

        Ok((channels_manager, agent_receiver))
    }

    pub fn reconnect_channels(&mut self) -> Result<(), String> {
        log_info!(
            self.logger,
            "Reconectando a canales con IPs: {:?}",
            self.cluster_ips
        );
        let cluster_ips = self.cluster_ips.clone();

        for ip in cluster_ips {
            match Client::new(&ip) {
                Some(client) => {
                    self.client = client;
                    self.subscribe_to_saved_channels()?;
                    match self.start_listening_to_channels() {
                        Ok(_) => log_info!(self.logger, "Reconectado a canales en {}", ip),
                        Err(e) => {
                            log_error!(
                                self.logger,
                                "Error al iniciar escucha de canales en {}: {}",
                                ip,
                                e
                            );
                            continue; // Intentar con el siguiente IP
                        }
                    }
                    return Ok(());
                }
                None => {
                    log_error!(
                        self.logger,
                        "Error al reconectar a {}: No se pudo crear el cliente",
                        ip
                    );
                }
            }
        }
        log_error!(self.logger, "No se pudo reconectar a ningún canal");
        Err("No se pudo reconectar a ningún canal".to_string())
    }

    fn start_listening_to_channels(&mut self) -> Result<(), String> {
        log_info!(self.logger, "Iniciando escucha de canales");
        //esta es la funcion propia de RedisRouter que se encarga de escuchar los canales
        let sender = self.agent_sender.clone();
        let mut stream = self.get_channels_stream(); // Obtenés el stream del Client
        let logger_ref = self.logger.clone();

        thread::spawn(move || {
            loop {
                let mut data = [0; 2048];
                match stream.read(&mut data) {
                    Ok(0) => {
                        log_error!(logger_ref, "Stream cerrado, finalizando thread de canales");
                        let _ = sender.send(vec![]); // Enviar un mensaje vacío para indicar cierre
                        break;
                    }
                    Ok(value) => {
                        let _ = sender.send(data[..value].to_vec());
                    }
                    Err(e) => {
                        log_error!(logger_ref, "Error al leer del stream: {}", e);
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
            match self.subscribe_to_channel_without_response(&channel) {
                Ok(_) => log_info!(self.logger, "Suscrito al canal: {}", channel),
                Err(e) => log_error!(
                    self.logger,
                    "Error al suscribirse al canal {}: {}",
                    channel,
                    e
                ),
            }
        }
        Ok(())
    }

    pub fn subscribe_to_channel(&mut self, channel: &str) -> Result<RespValue, String> {
        let subscribe = format!("subscribe {}", channel);
        log_info!(self.logger, "{}", subscribe);
        self.subscribed_channels.push(channel.to_string());
        send_message(
            &mut self.client,
            &format!("subscribe {}", channel),
            self.logger.clone(),
        )
    }

    pub fn subscribe_to_channel_without_response(&mut self, channel: &str) -> Result<(), String> {
        let subscribe = format!("subscribe {}", channel);
        log_info!(self.logger, "{}", subscribe);
        self.subscribed_channels.push(channel.to_string());
        send_message_without_response(
            &mut self.client,
            &format!("subscribe {}", channel),
            self.logger.clone(),
        )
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
        log_info!(self.logger, "{}", to_print);
        send_message(
            &mut self.client,
            &format!("publish {} {}", channel, message),
            self.logger.clone(),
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
            self.logger.clone(),
        )
    }
}

fn send_message(
    client: &mut Client,
    message: &str,
    logger: Sender<Vec<u8>>,
) -> Result<RespValue, String> {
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

fn send_message_without_response(
    client: &mut Client,
    message: &str,
    logger: Sender<Vec<u8>>,
) -> Result<(), String> {
    // Enviar el mensaje
    log_info!(logger, "Enviando mensaje: {}", message);
    client
        .send_message(message)
        .map_err(|e| format!("Error al enviar mensaje: {}", e))?;
    Ok(())
}
