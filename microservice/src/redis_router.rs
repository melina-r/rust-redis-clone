use std::sync::{Arc, Mutex};
use std::thread;
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender},
};

use protocol::resp_value::RespValue;

use crate::{
    channels_manager::ChannelsManager, cluster_node::ClusterNode, log_error, log_info,
    redis_router_error::RedisRouterError,
};

pub struct RedisRouter {
    pub channels_manager: Arc<Mutex<ChannelsManager>>,
    pub cluster_nodes: HashMap<String, ClusterNode>,
    pub ip_current_node: String,
    cluster_ips: Vec<String>,
    agent_sender: Sender<Vec<u8>>,
    channels_manager_receiver: Arc<Mutex<Receiver<Vec<u8>>>>,
    intra: bool,
    logger: Sender<Vec<u8>>,
}

impl RedisRouter {
    pub fn new(
        addresses: Vec<String>,
        intra: bool,
        logger: Sender<Vec<u8>>,
    ) -> Result<(RedisRouter, Receiver<Vec<u8>>), String> {
        let main_node = RedisRouter::connect_first(&addresses, logger.clone())
            .map_err(|e| format!("Error al conectar con cluster: {}", e))?;
        let ip_current_node = main_node.get_addr();

        let mut cluster_nodes = HashMap::new();
        cluster_nodes.insert(main_node.get_addr(), main_node);

        let (agent_sender, agent_receiver) = std::sync::mpsc::channel();

        let cluster_ips = get_cluster_ips(
            cluster_nodes.get_mut(&ip_current_node).unwrap(),
            intra,
            logger.clone(),
        )
        .map_err(|e| format!("Error al obtener IPs del cluster: {}", e))?;

        let (channels_manager, channels_manager_receiver) =
            ChannelsManager::new(cluster_ips.clone(), logger.clone())
                .map_err(|e| format!("Fallo conexion a canales: {}", e))?;
        let channels_manager = Arc::new(Mutex::new(channels_manager));
        let channels_manager_receiver = Arc::new(Mutex::new(channels_manager_receiver));

        let mut router = RedisRouter {
            channels_manager,
            cluster_nodes,
            ip_current_node: ip_current_node.clone(),
            cluster_ips,
            agent_sender,
            channels_manager_receiver,
            intra,
            logger,
        };

        router.start_listening_to_channels()?;
        Ok((router, agent_receiver))
    }

    fn connect_first(addresses: &[String], logger: Sender<Vec<u8>>) -> Result<ClusterNode, String> {
        if addresses.is_empty() {
            return Err("Lista de direcciones vacía".into());
        }

        let mut errors = Vec::new();

        for addr in addresses {
            log_info!(logger, "Intentando conectar a {}", addr);
            match ClusterNode::new(addr) {
                Ok(node) => {
                    return Ok(node);
                }
                Err(e) => {
                    errors.push(format!("{addr}: {e}"));
                }
            }
        }

        Err(format!(
            "No se logró conexión con ningún nodo. Errores: {}",
            errors.join(" | ")
        ))
    }

    pub fn get_current_node(&mut self) -> Result<&mut ClusterNode, String> {
        log_info!(self.logger, "Nodo actual: {}", self.ip_current_node);
        self.cluster_nodes
            .get_mut(&self.ip_current_node)
            .ok_or("Nodo actual no encontrado".to_string())
    }

    /* pub fn start_channels_connection(&mut self) -> Result<(), String> {
        match send_message(&mut self.channels_client, "channels") {
            Ok(_) => Ok(()),
            Err(_) => Err("No se pudo establecer la conexión de channels".to_string()),
        }
    } */

    fn start_listening_to_channels(&mut self) -> Result<(), String> {
        //esta es la funcion propia de RedisRouter que se encarga de escuchar los canales
        let sender = self.agent_sender.clone();
        let channels_manager_mutex = self.channels_manager.clone();
        let channels_manager_receiver = self.channels_manager_receiver.clone();
        let logger_clone = self.logger.clone();
        thread::spawn(move || {
            loop {
                let message_result = {
                    log_info!(logger_clone, "Haciendo lock para aguardar proximo mensaje");
                    let receiver_guard = channels_manager_receiver.lock().unwrap();
                    log_info!(
                        logger_clone,
                        "Lock obtenido para aguardar proximo mensaje, esperando mensaje"
                    );
                    receiver_guard.recv()
                };

                match message_result {
                    Ok(data) => {
                        if data.is_empty() {
                            {
                                log_info!(
                                    logger_clone,
                                    "Haciendo lock para reconectar con channels por data empty"
                                );
                                let _ = channels_manager_mutex.lock().unwrap().reconnect_channels();
                                log_info!(logger_clone, "Reconexión con channels completa");

                                if let Ok(rx) = channels_manager_receiver.lock() {
                                    while let Ok(d) = rx.try_recv() {
                                        if !d.is_empty() {
                                            let _ = sender.send(d);
                                        }
                                    }
                                }
                            }
                        } else {
                            let _ = sender.send(data);
                            log_info!(logger_clone, "Mensaje recibido y enviado al agente");
                        }
                    }
                    Err(_) => {
                        log_info!(
                            logger_clone,
                            "Haciendo lock para reconectar con channels por error"
                        );
                        let _ = channels_manager_mutex.lock().unwrap().reconnect_channels();
                        log_info!(logger_clone, "Reconexión con channels completa");

                        if let Ok(rx) = channels_manager_receiver.lock() {
                            while let Ok(d) = rx.try_recv() {
                                if !d.is_empty() {
                                    let _ = sender.send(d);
                                }
                            }
                        }
                    }
                }
            }
        });

        Ok(())
    }

    pub fn send_command_message(&mut self, message: &str) -> Result<RespValue, RedisRouterError> {
        log_info!(self.logger, "Enviando comando: {}", message);

        match self.get_current_node() {
            Ok(node) => match node.send_command(message) {
                Ok(resp) => match &resp {
                    RespValue::Error(e) => {
                        let parts: Vec<&str> = e.split_whitespace().collect();
                        log_error!(self.logger, "Error de Redis: {}", e);
                        if let Some(&"-MOVED") = parts.first() {
                            if let Some(&new_address) = parts.get(2) {
                                self.redirect(new_address)?;
                                return self.send_command_message(message);
                            }
                        }
                        Ok(resp)
                    }
                    _ => Ok(resp),
                },
                Err(e) => {
                    self.find_new_main_node()?;
                    log_error!(self.logger, "HA PASADO ALGO MALO: {}", e);
                    Err(e)
                }
            },
            Err(e) => {
                log_error!(self.logger, "Error al obtener el nodo actual ACA: {}", e);
                self.find_new_main_node()?;
                Err(RedisRouterError::Error(e))
            }
        }
    }

    pub fn subscribe_to_channel(&mut self, channel: &str) -> Result<RespValue, String> {
        self.channels_manager
            .lock()
            .unwrap()
            .subscribe_to_channel(channel)
            .map_err(|e| format!("Error al suscribirse al canal {}: {}", channel, e))
    }

    pub fn subscribe_to_channel_without_response(&mut self, channel: &str) -> Result<(), String> {
        self.channels_manager
            .lock()
            .unwrap()
            .subscribe_to_channel_without_response(channel)
            .map_err(|e| format!("Error al suscribirse al canal {}: {}", channel, e))
    }

    pub fn publish_to_channel(
        &mut self,
        channel: &str,
        message: &str,
    ) -> Result<RespValue, String> {
        self.channels_manager
            .lock()
            .unwrap()
            .publish_to_channel(channel, message)
            .map_err(|e| format!("Error al publicar en el canal {}: {}", channel, e))
    }

    pub fn publish_to_channel_without_response(
        &mut self,
        channel: &str,
        message: &str,
    ) -> Result<(), String> {
        self.channels_manager
            .lock()
            .unwrap()
            .publish_to_channel_without_response(channel, message)
            .map_err(|e| format!("Error al publicar en el canal {}: {}", channel, e))
    }

    /* pub fn get_channels_stream(&mut self) -> std::net::TcpStream {
        self.channels_client
            .stream
            .try_clone()
            .expect("Error al clonar el stream de canales")

        //TODO: sacar ese expect
    } */

    pub fn redirect(&mut self, new_address: &str) -> Result<(), RedisRouterError> {
        // Redirigir a un nuevo nodo
        if let Some(_node) = self.cluster_nodes.get_mut(new_address) {
            self.ip_current_node = new_address.to_string();
            Ok(())
        } else {
            let new_node = match ClusterNode::new(new_address) {
                Ok(node) => node,
                Err(_e) => {
                    self.find_new_main_node()?;
                    return Ok(()); // Si no se pudo crear el nodo, buscamos uno nuevo
                }
            };
            self.cluster_nodes.insert(new_address.to_string(), new_node);
            self.ip_current_node = new_address.to_string();
            Ok(())
        }
    }

    pub fn find_new_main_node(&mut self) -> Result<(), RedisRouterError> {
        // Buscar un nuevo nodo principal
        let mut found = false;
        let mut new_ips = Vec::new();
        let cluster_ips = self.cluster_ips.clone();
        log_info!(
            self.logger,
            "Buscando nuevo nodo principal entre: {:?}",
            cluster_ips
        );
        for addr in &cluster_ips {
            log_info!(self.logger, "Probando con nodo: {}", addr);
            match self.cluster_nodes.get_mut(addr) {
                Some(node) => {
                    // Si el nodo ya esta en la lista, no hacer nada
                    match get_cluster_ips(node, self.intra, self.logger.clone()) {
                        Ok(ips) => {
                            //self.cluster_ips = ips;
                            self.ip_current_node = addr.clone();
                            new_ips = ips;
                            log_info!(self.logger, "Nodo encontrado: {}", addr);
                            found = true;
                            break; // Salimos del bucle si encontramos un nodo que devolvio neighbors. Asumimos que funciona
                        }
                        Err(_e) => {
                            continue; // Si hay un error al obtener los IPs, continuamos con el siguiente nodo
                        }
                    }
                }
                None => {
                    // Si no tenemos registrado un nodo con esa direccion, lo creamos y lo guardamos
                    match self.create_new_node(addr) {
                        Ok(_) => {
                            match self.cluster_nodes.get_mut(addr) {
                                Some(new_node) => {
                                    match get_cluster_ips(new_node, self.intra, self.logger.clone())
                                    {
                                        Ok(ips) => {
                                            self.ip_current_node = addr.clone();
                                            new_ips = ips;
                                            log_info!(self.logger, "Nuevo nodo creado: {}", addr);
                                            found = true;
                                            //self.cluster_nodes.insert(addr.to_string(), new_node);
                                            break;
                                        }
                                        Err(_e) => {
                                            continue; // Si hay un error al obtener los IPs, continuamos con el siguiente nodo
                                        }
                                    }
                                }
                                None => {
                                    continue;
                                }
                            }
                        }
                        Err(_e) => {
                            continue;
                        }
                    }
                }
            }
        }
        if found {
            // Evitar elementos repetidos en cluster_ips
            for ip in new_ips {
                if !self.cluster_ips.contains(&ip) {
                    self.cluster_ips.push(ip);
                }
            }
            log_info!(self.logger, "Haciendo lock en find new main node");
            self.channels_manager
                .lock()
                .unwrap()
                .set_cluster_ips(self.cluster_ips.clone());
            log_info!(self.logger, "lock liberado en find new main node");
            log_info!(
                self.logger,
                "Nuevo nodo principal encontrado: {}",
                self.ip_current_node
            );
            log_info!(
                self.logger,
                "IPs del cluster actualizadas: {:?}",
                self.cluster_ips
            );
            Ok(())
        } else {
            log_error!(self.logger, "No se pudo encontrar un nuevo nodo principal");
            Err(RedisRouterError::CannotFindNewNode)
        }
    }

    fn create_new_node(&mut self, addr: &str) -> Result<(), RedisRouterError> {
        let new_node = ClusterNode::new(addr).map_err(|e: String| {
            RedisRouterError::NodeConnectionError(format!(
                "Error al conectar con el nodo {}: {}",
                addr, e
            ))
        })?;
        self.cluster_nodes.insert(addr.to_string(), new_node);
        Ok(())
    }
}

fn get_cluster_ips(
    node: &mut ClusterNode,
    intra: bool,
    logger: Sender<Vec<u8>>,
) -> Result<Vec<String>, RedisRouterError> {
    match node.send_command("neighbors") {
        Ok(RespValue::Array(Some(items))) => {
            Ok(items
                .iter()
                .filter_map(|item| {
                    match item {
                        RespValue::BulkString(Some(s)) => {
                            log_info!(logger, "Procesando neighbor: {}", s);
                            let parts: Vec<&str> = s.split_whitespace().collect();
                            if Some(&"00000000-0000-0000-0000-000000000000") == parts.get(2) {
                                //TODO: refactorizar tema de 0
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
                                            log_info!(
                                                logger,
                                                "IP obtenida: {}, Puerto cliente: {}",
                                                ip,
                                                client_port
                                            );
                                            return Some(format!("{}:{}", ip, client_port));
                                        }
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
        Ok(_) => Err(RedisRouterError::Error(
            "Respuesta inesperada al obtener neighbors".to_string(),
        )),
        Err(e) => Err(e),
    }
}
