use client::client::Client;
use protocol::resp_value::RespValue;

use crate::redis_router_error::RedisRouterError;

pub struct ClusterNode {
    ip: String,
    port: u16,
    client: Client,
}

impl ClusterNode {
    pub fn new(address: &str) -> Result<ClusterNode, String> {
        let parts: Vec<&str> = address.split(':').collect();
        if parts.len() != 2 {
            return Err("Dirección inválida, debe ser 'ip:port'".to_string());
        }
        //let ip = parts[0].parse().map_err(|_| "IP inválida".to_string())?;
        let port = parts[1]
            .parse()
            .map_err(|_| "Puerto inválido".to_string())?;

        let mut client = Client::new(address).ok_or("Fallo al crear el cliente".to_string())?;
        //start_commands_connection(&mut client)?;

        Ok(ClusterNode { ip: parts[0].to_owned(), port, client })
    }

    pub fn get_addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    pub fn set_client(&mut self, client: Client) {
        self.client = client;
    }

    pub fn send_command(&mut self, message: &str) -> Result<RespValue, RedisRouterError> {
        match send_message(&mut self.client, message) {
            Ok(resp) => Ok(resp),
            Err(e) => {
                self.connect_node()
                    .map_err(|_| RedisRouterError::NodeConnectionError(self.get_addr()))?;

                println!("Error al enviar comando: {}", e);
                send_message(&mut self.client, message)
                    .map_err(|_| RedisRouterError::NodeConnectionError(self.get_addr()))
            }
        }
    }

    pub fn connect_node(&mut self) -> Result<(), RedisRouterError> {
        let addr = self.get_addr();

        let mut client =
            Client::new(&addr).ok_or(RedisRouterError::NodeConnectionError(addr.clone()))?;

        let _ = start_commands_connection(&mut client);
        self.client = client;

        Ok(())
    }
}

fn start_commands_connection(client: &mut Client) -> Result<(), String> {
    match send_message(client, "comandos") {
        Ok(_) => Ok(()),
        Err(_) => Err("No se pudo establecer la conexión de comandos".to_string()),
    }
}

fn send_message(client: &mut Client, message: &str) -> Result<RespValue, String> {
    // Enviar el mensaje
    println!("Enviando mensaje: {}", message);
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
