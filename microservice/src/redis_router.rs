use std::{collections::HashMap, sync::mpsc::{Receiver, Sender}};
use std::thread;
use std::sync::{Arc, Mutex};

use protocol::resp_value::RespValue;

use crate::{cluster_node::ClusterNode, redis_router_error::RedisRouterError, channels_manager::ChannelsManager};

pub struct RedisRouter {
    pub channels_manager: Arc<Mutex<ChannelsManager>>,
    pub cluster_nodes: HashMap<String, ClusterNode>,
    pub ip_current_node: String,
    cluster_ips: Vec<String>,
    agent_sender: Sender<Vec<u8>>,
    channels_manager_receiver: Arc<Mutex<Receiver<Vec<u8>>>>,
}

const ADDR_NODE_1: &str = "127.0.0.1:6379";
const _ADDR_NODE_2: &str = "127.0.0.1:6389";



impl RedisRouter {
    pub fn new() -> Result<(RedisRouter, Receiver<Vec<u8>>), String> {
        //TODO: que itere sobre tres nodos y se conecte al que este disponible
        let mut main_node = ClusterNode::new(ADDR_NODE_1)
            .map_err(|e| format!("Error al conectar con cluster: {}", e))?;
        let ip_current_node = main_node.get_addr();

        let mut cluster_nodes = HashMap::new();
        let (agent_sender, agent_receiver) = std::sync::mpsc::channel();

        
        let cluster_ips = get_cluster_ips(&mut main_node)
        .map_err(|e| format!("Error al obtener IPs del cluster: {}", e))?;
        cluster_nodes.insert(main_node.get_addr(), main_node);

        let (channels_manager, channels_manager_receiver) = ChannelsManager::new(cluster_ips.clone()).map_err(|e| format!("Fallo conexion a canales: {}", e))?;
        let channels_manager = Arc::new(Mutex::new(channels_manager));
        let channels_manager_receiver = Arc::new(Mutex::new(channels_manager_receiver));


        let mut router = RedisRouter {
            channels_manager: channels_manager,
            cluster_nodes,
            ip_current_node: ip_current_node.clone(),
            cluster_ips,
            agent_sender,
            channels_manager_receiver,
        };



        router.start_listening_to_channels()?;
        Ok((router, agent_receiver))
    }

    pub fn get_current_node(&mut self) -> Result<&mut ClusterNode, String> {
        println!("{}", self.ip_current_node);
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

    fn start_listening_to_channels(&mut self) -> Result<(), String > {
        //esta es la funcion propia de RedisRouter que se encarga de escuchar los canales
        let sender = self.agent_sender.clone();
        let channels_manager_mutex = self.channels_manager.clone();
        let channels_manager_receiver = self.channels_manager_receiver.clone();

        thread::spawn(move || {

            loop {
                let message_result = match channels_manager_receiver.lock(){
                        Ok(receiver_guard) => receiver_guard.recv(),
                        Err(_) => return Err::<(),String>("Error al lockear receiver de channels manager".to_string()),
                };

                match message_result {

                    Ok(data) => {
                        if data.len() == 0 {
                            let _ = match channels_manager_mutex.lock(){
                                Ok(mut channels_manager) => channels_manager.reconnect_channels(),
                                Err(_) => return Err("Error al lockear channels manager".to_string()),
                            };
                        } else {
                            let _ = sender.send(data);
                        }
                    }
                    Err(_) => {
                        let _ = match channels_manager_mutex.lock(){
                            Ok(mut channels_manager) => channels_manager.reconnect_channels(),
                            Err(_) => return Err("Error al lockear channels manager".to_string()),
                        };
                    }

                }

            }
        });

        Ok(())
    }


    pub fn send_command_message(&mut self, message: &str) -> Result<RespValue, RedisRouterError> {
        println!("Enviando comando: {}", message);
        match self.get_current_node() {
            Ok(node) => match node.send_command(message) {
                Ok(resp) => match &resp {
                    RespValue::Error(e) => {
                        let parts: Vec<&str> = e.split_whitespace().collect();
                        println!("Error de Redis: {}", e);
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
                    println!("HA PASADO ALGO MALO: {}", e);
                    Err(e)
                }
            },
            Err(e) => {
                println!("Error al obtener el nodo actual ACA: {}", e);
                self.find_new_main_node()?;
                Err(RedisRouterError::Error(e))
            }
        }
    }

    pub fn subscribe_to_channel(&mut self, channel: &str) -> Result<RespValue, String> {
        match self.channels_manager.lock(){
            Ok(mut channels_manager_locked) => channels_manager_locked.subscribe_to_channel(channel)
            .map_err(|e| format!("Error al suscribirse al canal {}: {}", channel, e)),
            Err(_) => Err("Error al lockear channels_manager".to_string()),
        }
    }

    pub fn subscribe_to_channel_without_response(&mut self, channel: &str) -> Result<(), String> {
        match self.channels_manager.lock(){
            Ok(mut channels_manager_locked) => channels_manager_locked.subscribe_to_channel_without_response(channel)
            .map_err(|e| format!("Error al suscribirse al canal {}: {}", channel, e)),
            Err(_) => Err("Error al lockear channels_manager".to_string()),
        }
    }

    pub fn publish_to_channel(
        &mut self,
        channel: &str,
        message: &str,
    ) -> Result<RespValue, String> {
        match self.channels_manager.lock(){
            Ok(mut channels_manager_locked) => channels_manager_locked.publish_to_channel(channel, message)
            .map_err(|e| format!("Error al suscribirse al canal {}: {}", channel, e)),
            Err(_) => Err("Error al lockear channels_manager".to_string()),
        }
    }

    pub fn publish_to_channel_without_response(
        &mut self,
        channel: &str,
        message: &str,
    ) -> Result<(), String> {
        match self.channels_manager.lock(){
            Ok(mut channels_manager_locked) => channels_manager_locked.publish_to_channel_without_response(channel, message)
            .map_err(|e| format!("Error al suscribirse al canal {}: {}", channel, e)),
            Err(_) => Err("Error al lockear channels_manager".to_string()),
        }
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
        println!("Buscando nuevo nodo principal entre: {:?}", cluster_ips);
        for addr in &cluster_ips {
            match self.cluster_nodes.get_mut(addr) {
                Some(node) => {
                    // Si el nodo ya esta en la lista, no hacer nada
                    match get_cluster_ips(node) {
                        Ok(ips) => {
                            //self.cluster_ips = ips;
                            self.ip_current_node = addr.clone();
                            new_ips = ips;
                            println!("Nodo encontrado: {}", addr);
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
                                    match get_cluster_ips(new_node) {
                                        Ok(ips) => {
                                            self.ip_current_node = addr.clone();
                                            new_ips = ips;
                                            println!("Nuevo nodo creado: {}", addr);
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
            match self.channels_manager.lock(){
                Ok(mut channels_manager_locked) => channels_manager_locked.set_cluster_ips(self.cluster_ips.clone()),
                Err(_) => return Err(RedisRouterError::CannotFindNewNode),
            }
            println!("Nuevo nodo principal encontrado: {}", self.ip_current_node);
            println!("IPs del cluster actualizadas: {:?}", self.cluster_ips);
            Ok(())
        } else {
            println!("No se pudo encontrar un nuevo nodo principal");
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
/*
fn send_message(client: &mut Client, message: &str) -> Result<RespValue, String> {
    // Enviar el mensaje
    println!("Enviando mensaje con repuesta: {}", message);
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

fn send_message_without_response(client: &mut Client, message: &str) -> Result<(), String> {
    // Enviar el mensaje
    println!("Enviando mensaje: {}", message);
    client
        .send_message(message)
        .map_err(|e| format!("Error al enviar mensaje: {}", e))?;
    Ok(())
}
*/
fn get_cluster_ips(node: &mut ClusterNode) -> Result<Vec<String>, RedisRouterError> {
    match node.send_command("neighbors") {
        Ok(RespValue::Array(Some(items))) => {
            Ok(items
                .iter()
                .filter_map(|item| {
                    match item {
                        RespValue::BulkString(Some(s)) => {
                            println!("Procesando item");
                            let parts: Vec<&str> = s.split_whitespace().collect();
                            if Some(&"00000000-0000-0000-0000-000000000000") == parts.get(2) { //TODO: refactorizar tema de 0
                                if let Some(addr_str) = parts.get(4) {
                                    let addr_parts: Vec<&str> = addr_str.split(':').collect();
                                    if addr_parts.len() == 2 {
                                        let ip = addr_parts[0];
                                        if let Ok(cluster_port) = addr_parts[1].parse::<u16>() {
                                            let client_port = cluster_port.saturating_sub(10000); // evita overflow
                                            println!(
                                                "IP obtenida: {}, Puerto cliente: {}",
                                                ip, client_port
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
