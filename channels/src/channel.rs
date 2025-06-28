use std::collections::HashMap;
use std::{io::Write, net::TcpStream};

use encrypted_connection::encryption::encrypt_message;
use protocol::serializer::Serializer;

use crate::errors::ChannelError;

#[derive(Default)]
pub struct Channel {
    name: String,
    subscribers: HashMap<String, TcpStream>,
}

impl Channel {
    pub fn new(name: &str) -> Channel {
        let subscribers = HashMap::new();
        Channel {
            name: name.to_string(),
            subscribers,
        }
    }

    /// Publica un mensaje en cada uno de los canales de los subscriptores.
    /// El mensaje se envía en un array con el siguiente formato:
    ///
    /// 1) message          // string literal "message"
    /// 2) channel          // nombre del canal
    /// 3) message_content  // contenido del mensaje a enviar
    ///
    /// En caso de que el canal no exista el mensaje se descarta.
    pub fn publish_message(&self, message: String) -> Result<(), std::io::Error> {
        let serializer = Serializer::new();
        for mut stream in self.subscribers.values() {
            let reply: [&String; 3] = [&"message".to_string(), &self.name, &message];
            let msg = serializer.serialize_bulk_strings_array_with_references(&reply);
            let crypted_msg = encrypt_message(&msg)
                .unwrap_or_else(|_| {
                    println!("Error al cifrar el mensaje.");
                    msg
                });
            stream.write_all(&crypted_msg)?;
            if stream.flush().is_err() {
                println!("Error al enviar la respuesta.")
            }
        }

        Ok(())
    }

    /// Elimina al cliente de la lista de subscriptores del canal especificado y le envía un mensaje
    /// de éxito con el formato:
    ///
    /// 1) unsubscribe      // string literal "unsubscribe"
    /// 2) channel          // nombre del canal
    /// 3) sub_count        // cantidad de subscripciones total del cliente
    ///
    /// En caso de que el canal no exista retorna `ChannelError::SubscriptionNotFound`.
    pub fn remove_subscriber(
        &mut self,
        id: &String,
        subscriptions_count: i16,
    ) -> Result<(), std::io::Error> {
        let mut stream = match self.subscribers.remove(id) {
            Some(tcp) => tcp,
            None => return Err(ChannelError::SubscriptionNotFound.into()),
        };

        let serializer = Serializer::new();
        let subs = subscriptions_count - 1;
        let reply: [&String; 3] = [&"unsubscribe".to_string(), &self.name, &subs.to_string()];
        let msg = serializer.serialize_bulk_strings_array_with_references(&reply);
        let crypted_msg = encrypt_message(&msg)
            .unwrap_or_else(|_| {
                println!("Error al cifrar el mensaje.");
                msg
            });
        stream.write_all(&crypted_msg).unwrap_or_else(| _| {
            println!("Error al enviar la respuesta.");
        });
        if stream.flush().is_err() {
            println!("Error al enviar la respuesta.")
        }

        Ok(())
    }

    /// Agrega al cliente a la lista de subscriptores del canal especificado y le envía un mensaje
    /// de éxito con el formato:
    ///
    /// 1) subscribe        // string literal "subscribe"
    /// 2) channel          // nombre del canal
    /// 3) sub_count        // cantidad de subscripciones total del cliente
    ///
    /// En caso de que el canal no exista se crea.
    pub fn add_subscriber(
        &mut self,
        id: &String,
        stream: TcpStream,
        subscriptions_count: i16,
    ) -> Result<(), std::io::Error> {
        self.subscribers.insert(id.to_string(), stream);

        let serializer = Serializer::new();
        let subs = subscriptions_count + 1;
        let reply: [&String; 3] = [&"subscribe".to_string(), &self.name, &subs.to_string()];
        let msg = serializer.serialize_bulk_strings_array_with_references(&reply);

        let tcp = match self.subscribers.get_mut(id) {
            Some(val) => val,
            None => return Err(ChannelError::InvalidChannel.into()),
        };

        let encrypted_msg = encrypt_message(&msg)
            .unwrap_or_else(|_| {
                println!("Error al cifrar el mensaje.");
                msg
            });
        tcp.write_all(&encrypted_msg)?;

        if tcp.flush().is_err() {
            println!("Error al enviar la respuesta.")
        }

        Ok(())
    }

    pub fn has_subscribers(&self) -> bool {
        !self.subscribers.is_empty()
    }

    pub fn is_subscribed(&self, id: &String) -> bool {
        self.subscribers.contains_key(id)
    }
}
