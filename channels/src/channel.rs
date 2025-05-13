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
        for mut stream in self.subscribers.values() {
            let type_msg = serializer.serialize_simple_string("message");
            let channel = serializer.serialize_simple_string(&self.name);
            let msg = serializer.serialize_simple_string(&message);

            println!("Enviando respuesta al cliente...");
            stream.write_all(&type_msg)?;
            stream.write_all(&channel)?;
            stream.write_all(&msg)?;
            stream.write_all(b"\n")?;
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
        let type_msg = serializer.serialize_simple_string("unsubscribe");
        let channel = serializer.serialize_simple_string(&self.name);
        let count = serializer.serialize_integer_from_i16(&(&subscriptions_count - 1));
        
        println!("Enviando respuesta al cliente {}...", id);
        stream.write_all(&type_msg)?;
        stream.write_all(&channel)?;
        stream.write_all(&count)?;
        stream.write_all(b"\n")?;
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
        let type_msg = serializer.serialize_simple_string("subscribe");
        let channel = serializer.serialize_simple_string(&self.name);
        let count = serializer.serialize_integer_from_i16(&(&subscriptions_count - 1));

        let tcp = match self.subscribers.get_mut(id) {
            Some(val) => val,
            None => return Err(ChannelError::InvalidChannel.into())
        };
        println!("Enviando respuesta al cliente {}...", id);
        tcp.write_all(&type_msg)?;
        tcp.write_all(&channel)?;
        tcp.write_all(&count)?;
        tcp.write_all(b"\n")?;
        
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
