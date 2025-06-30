use std::{collections::HashMap, sync::mpsc::Receiver};

use client::client::Client;

use protocol::resp_value::RespValue;

use crate::{cluster_node::ClusterNode, redis_router_error::RedisRouterError};

pub struct RedisRouter {
    pub channels_client: Client,
    pub cluster_nodes: HashMap<String, ClusterNode>,
    pub ip_current_node: String,
    cluster_ips: Vec<String>,
}

const ADDR_NODE_1: &str = "127.0.0.1:6379";
const ADDR_NODE_2: &str = "127.0.0.1:6389";

impl RedisRouter {

    pub fn new() -> Result<RedisRouter, String> {
        let main_node = ClusterNode::new(ADDR_NODE_1).map_err(|e| format!("Error al conectar con cluster: {}", e))?;
        let ip_current_node = main_node.get_addr();
    
        let mut cluster_nodes = HashMap::new();
        cluster_nodes.insert(
            main_node.get_addr(),
            main_node,
        );

        let mut router = RedisRouter {
            channels_client: Client::new(ADDR_NODE_1).ok_or("Fallo conexion a canales")?,
            cluster_nodes,
            ip_current_node: ip_current_node.clone(),
            cluster_ips: vec![ADDR_NODE_1.to_string(), ADDR_NODE_2.to_string()],
        };
        
        router.start_channels_connection()?;
        Ok(router)
    }

    pub fn get_current_node(&mut self) -> Result<&mut ClusterNode, String> {
        println!("{}", self.ip_current_node);
        self.cluster_nodes.get_mut(&self.ip_current_node)
            .ok_or("Nodo actual no encontrado".to_string())
    }

    pub fn start_channels_connection(&mut self) -> Result<(), String> {
        match send_message(&mut self.channels_client, "channels") {
            Ok(_) => Ok(()),
            Err(_) => Err("No se pudo establecer la conexión de channels".to_string()),
        }
    }

    pub fn send_command_message(&mut self, message: &str) -> Result<RespValue, RedisRouterError> {
        println!("Enviando comando: {}", message);
        match self.get_current_node() {
            Ok(node) => {
                match node.send_command(message) {
                    Ok(resp) => {
                        match &resp {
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
                        }
                    },
                    Err(e) => {
                        println!("HA PASADO ALGO MALO: {}", e);
                        Err(e)
                    }
                }
            },
            Err(e) => Err(RedisRouterError::Error(e)),
        }
    }
    
    pub fn send_channels_message(&mut self, message: &str) -> Result<RespValue, RedisRouterError> {
        println!("Enviando comando de canal: {}", message);
        match self.get_current_node() {
            Ok(node) => {
                match node.send_channels_command(message) {
                    Ok(resp) => {
                        match &resp {
                            RespValue::Error(e) => {
                                let parts: Vec<&str> = e.split_whitespace().collect();
                                println!("Error de Redis: {}", e);
                                if let Some(&"-MOVED") = parts.first() {
                                    if let Some(&new_address) = parts.get(2) {
                                        self.redirect(new_address)?;
                                        return self.send_channels_message(message);
                                    }
                                }
                                Ok(resp)
                            }
                            _ => Ok(resp),
                        }
                    },
                    Err(e) => {
                        println!("HA PASADO ALGO MALO: {}", e);
                        Err(e)
                    }
                }
            },
            Err(e) => Err(RedisRouterError::Error(e)),
        }
    }


    /* pub fn subscribe_to_channel(&mut self, channel: &str) -> Result<RespValue, String> {
        let subscribe = format!("subscribe {}", channel);
        println!("{}", subscribe);
        send_message(&mut self.channels_client, &format!("subscribe {}", channel))
    } */
    pub fn subscribe_to_channel(&mut self, channel: &str) -> Result<RespValue, String> {
        let subscribe = format!("subscribe {}", channel);
        println!("{}", subscribe);
        let message = format!("subscribe {}", channel);
        match self.send_channels_message(&message) {
            Ok(resp) => {
                match self.get_current_node() {
                    Ok(node) => {
                        node.add_known_channel(channel.to_string());
                        Ok(resp)
                    },
                    Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
                }
            },
            Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
        }
    }


    /* pub fn subscribe_to_channel_without_response(&mut self, channel: &str) -> Result<(), String> {
        let subscribe = format!("subscribe {}", channel);
        println!("{}", subscribe);
        send_message_without_response(&mut self.channels_client, &format!("subscribe {}", channel))
    } */

    pub fn subscribe_to_channel_without_response(&mut self, channel: &str) -> Result<(), String> {
        let subscribe = format!("subscribe {}", channel);
        println!("{}", subscribe);
        let message = format!("subscribe {}", channel);
        match self.send_channels_message(&message) {
            Ok(resp) => {
                match self.get_current_node() {
                    Ok(node) => {
                        node.add_known_channel(channel.to_string());
                        Ok(())
                    },
                    Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
                }
            },
            Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
        }
    }

    pub fn start_reading_responses(&self) -> Receiver<String>{
        self.channels_client.read_responses_with_receiver()
    }

    /* pub fn publish_to_channel(&mut self, channel: &str, message: &str) -> Result<RespValue, String> {
        let to_print = format!("publish {} {}", channel, message);
        println!("{}", to_print);
        send_message(&mut self.channels_client, &format!("publish {} {}", channel, message))
    } */
    pub fn publish_to_channel(&mut self, channel: &str, message: &str) -> Result<RespValue, String> {
        let publish_message = format!("publish {} {}", channel, message);
        println!("{}", publish_message);
        match self.send_channels_message(&publish_message) {
            Ok(resp) => {
                match self.get_current_node() {
                    Ok(node) => {
                        Ok(resp)
                    },
                    Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
                }
            },
            Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
        }
    }
    
    /* pub fn publish_to_channel_without_response(&mut self, channel: &str, message: &str) -> Result<(), String> {
        let to_print = format!("publish {} {}", channel, message);
        println!("{}", to_print);
        send_message_without_response(&mut self.channels_client, &format!("publish {} {}", channel, message))
    } */
    pub fn publish_to_channel_without_response(&mut self, channel: &str, message: &str) -> Result<(), String> {
        let publish_message = format!("publish {} {}", channel, message);
        println!("{}", publish_message);
        match self.send_channels_message(&publish_message) {
            Ok(_) => {
                match self.get_current_node() {
                    Ok(node) => {
                        Ok(())
                    },
                    Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
                }
            },
            Err(e) => Err(RedisRouterError::Error(e.to_string()).to_string()),
        }
    }

    pub fn get_channels_stream(&mut self) -> std::net::TcpStream {
        self.channels_client.stream.try_clone()
            .expect("Error al clonar el stream de canales")
    }

    pub fn redirect(&mut self, new_address: &str) -> Result<(), RedisRouterError> {
        // Redirigir a un nuevo nodo
        if let Some(_node) = self.cluster_nodes.get_mut(new_address) {
            //self.channels_client = node.client.clone();
            self.ip_current_node = new_address.to_string();
            Ok(())
        } else {
            let new_node = ClusterNode::new(new_address)
                .map_err(|_e| RedisRouterError::NodeConnectionError(new_address.to_string()))?;
            self.cluster_nodes.insert(new_address.to_string(), new_node);
            self.ip_current_node = new_address.to_string();
            Ok(())
        }
    }


    pub fn find_new_main_node(&mut self) -> Result<(), RedisRouterError> {
        // Buscar un nuevo nodo principal
        let mut found = false;
        let mut new_ips = Vec::new();
        for addr in &self.cluster_ips {

            match self.cluster_nodes.get_mut(addr) {
                Some(node) => {
                    // Si el nodo ya está en la lista, no hacer nada
                    match get_cluster_ips(node) {
                        Ok(ips) => {
                            //self.cluster_ips = ips;
                            self.ip_current_node = addr.clone();
                            new_ips = ips;
                            found = true;
                            break; // Salimos del bucle si encontramos un nodo que devolvio neighbors. Asumimos que funciona
                        },
                        Err(_e) => {
                            continue; // Si hay un error al obtener los IPs, continuamos con el siguiente nodo
                        }
                    }
                },
                None => {
                    // Si no tenemos registrado un nodo con esa direccion, lo creamos y lo guardamos
                    /* let new_node = ClusterNode::new(addr)
                    .map_err(|e| format!("Error al conectar con el nodo {}: {}", addr, e))?;
                */
                    match ClusterNode::new(addr){
                        Ok(mut new_node) => {
                            match get_cluster_ips(&mut new_node) {
                                Ok(ips) => {
                                    self.ip_current_node = addr.clone();
                                    new_ips = ips;
                                    found = true;
                                    break;
                                },
                                Err(_e) => {
                                    continue; // Si hay un error al obtener los IPs, continuamos con el siguiente nodo
                                }
                            }
                        },
                        Err(e) => {
                            return Err(RedisRouterError::NodeConnectionError(format!("Error al conectar con el nodo {}: {}", addr, e)));
                        }
                    }
                }
            }
        }

        if found{
            self.cluster_ips = new_ips;
            Ok(())
        } else {
            Err(RedisRouterError::CannotFindNewNode)
        }
    }

    
}

fn send_message(client: &mut Client, message: &str) -> Result<RespValue, String> {
    // Enviar el mensaje
    println!("Enviando mensaje: {}", message);
    client.send_message(message)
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
    client.send_message(message)
        .map_err(|e| format!("Error al enviar mensaje: {}", e))?;
    Ok(())
}


fn get_cluster_ips(node: &mut ClusterNode) -> Result<Vec<String>, RedisRouterError> {
    match node.send_command("neighbors") {
        Ok(RespValue::Array(Some(items))) => {
            Ok(items.iter().filter_map(|item| {
                match item {
                    RespValue::BulkString(Some(s)) => {
                        let parts: Vec<&str> = s.split_whitespace().collect();
                        if let Some(addr_str) = parts.first() {
                            let addr_parts: Vec<&str> = addr_str.split(':').collect();
                            if addr_parts.len() == 2 {
                                let ip = addr_parts[0];
                                if let Ok(cluster_port) = addr_parts[1].parse::<u16>() {
                                    let client_port = cluster_port.saturating_sub(10000); // evita overflow
                                    return Some(format!("{}:{}", ip, client_port));
                                }
                            }
                        }
                        None
                    }
                    _ => None,
                }
            }).collect())
        }
        Ok(_) => {
            Err(RedisRouterError::Error("Respuesta inesperada al obtener neighbors".to_string()))
        }
        Err(e) => {
            Err(e)
        }
    }
}