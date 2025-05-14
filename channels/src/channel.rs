use std::{io::Write, net::TcpStream};
use std::collections::HashMap;

use protocol::serializer::Serializer;

use crate::errors::ChannelError;

#[derive(Default)]
pub struct Channel {
    name: String,
    subscribers: HashMap<String, TcpStream>
}

impl Channel {
    pub fn new(name: &str) -> Channel {
        let subscribers = HashMap::new();
        Channel { name: name.to_string(), subscribers }
    }

    pub fn publish_message(&self, message: String) -> Result<(), std::io::Error> {
        let serializer = Serializer::new();
        for (id, mut stream) in &self.subscribers {
            let reply: [&String; 3] = [&"message".to_string(), &self.name, &message];
            let msg = serializer.serialize_bulk_strings_array_with_references(&reply);

            println!("Enviando respuesta al cliente {}...", id);
            stream.write_all(&msg)?;
            if stream.flush().is_err() {
                println!("Error al enviar la respuesta.")
            }
            println!("respuestas enviadas.");
        }

        Ok(())
    }

    pub fn remove_subscriber(&mut self, id: &String, subscriptions_count: i16) -> Result<(), std::io::Error>{
        let mut stream = match self.subscribers.remove(id) {
            Some(tcp) => tcp,
            None => return Err(ChannelError::SubscriptionNotFound.into()),
        };

        let serializer = Serializer::new();
        // esto se deberia enviar como int pero no sé como se hace
        let subs = subscriptions_count - 1;
        let reply: [&String; 3] = [&"unsubscribe".to_string(), &self.name, &subs.to_string()];
        let msg = serializer.serialize_bulk_strings_array_with_references(&reply);
        
        println!("Enviando respuesta al cliente {}...", id);
        stream.write_all(&msg)?;
        if stream.flush().is_err() {
            println!("Error al enviar la respuesta.")
        }
        println!("respuestas enviadas.");

        Ok(())
    }

    pub fn add_subscriber(&mut self, id: &String, stream: TcpStream, subscriptions_count: i16) -> Result<(), std::io::Error> {
        println!("entramos a channel.add_subscriber");
        self.subscribers.insert(id.to_string(), stream);

        let serializer = Serializer::new();
        // esto se deberia enviar como int pero no sé como se hace
        let subs = subscriptions_count - 1;
        let reply: [&String; 3] = [&"subscribe".to_string(), &self.name, &subs.to_string()];
        let msg = serializer.serialize_bulk_strings_array_with_references(&reply);

        let tcp = match self.subscribers.get_mut(id) {
            Some(val) => val,
            None => return Err(ChannelError::InvalidChannel.into())
        };
        println!("Enviando respuesta al cliente {}...", id);
        tcp.write_all(&msg)?;
        
        if tcp.flush().is_err() {
            println!("Error al enviar la respuesta.")
        }
        println!("respuestas enviadas.");

        Ok(())
    }

    pub fn has_subscribers(&self) -> bool {
        !self.subscribers.is_empty()
    }

    pub fn is_subscribed(&self, id: &String) -> bool {
        self.subscribers.contains_key(id)
    }
}
