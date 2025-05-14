use std::{collections::HashMap, net::TcpStream};

use crate::{channel::Channel, errors::ChannelError};

#[derive(Default)]
pub struct ChannelController {
    channels: HashMap<String, Channel>
}

impl ChannelController {
    /// Crea una nueva instancia del ChannelController que permite gestionar los canales, agregar y eliminar
    /// subscriptores. Igual que enviar mensajes a traves de los mismos.
    pub fn new() -> ChannelController {
        let channels = HashMap::new(); 
        ChannelController { channels }
    }

    /// Crea un canal con el `name` como identificador. Un canal sólo existe mientras tenga algún subscriptor,
    /// por lo tanto para crearlo necesitamos recibir por parámetro los datos del cliente que desea 
    /// subscribirse al canal. La cantidad de subscripciones se pide para poder enviarle al usuario un 
    /// mensaje de respuesta según el formato de Redis.
    fn create_channel(&mut self, name: &String, subscriber: TcpStream, sub_id: &String, subscriptions: i16) -> Result<(), ChannelError>{
        let mut channel = Channel::new(name);
        if channel.add_subscriber(sub_id, subscriber, subscriptions).is_err() {
            println!("error al agregar el subscriptor.")
        };
        self.channels.insert(name.to_string(), channel);
        Ok(())
    }

    /// Envía un mensaje recibido por parámetro a todos los subscriptores del canal especificado.
    /// El mensaje se envía en un array con el siguiente formato:
    /// ```
    /// 1) message          // string literal "message"
    /// 2) channel          // nombre del canal 
    /// 3) message_content  // contenido del mensaje a enviar
    /// ```
    /// En caso de que el canal no exista el mensaje se descarta.
    pub fn publish_message(&self, channel: &String, message: String) -> Result<(), std::io::Error>{
        if let Some(chn) = self.channels.get(channel) {
            chn.publish_message(message)?
        }

        Ok(())
    }

    /// Agrega al cliente a la lista de subscriptores del canal especificado y le envía un mensaje
    /// de éxito con el formato:
    /// ```
    /// 1) subscribe        // string literal "subscribe"
    /// 2) channel          // nombre del canal 
    /// 3) sub_count        // cantidad de subscripciones total del cliente
    /// ```
    /// En caso de que el canal no exista se crea.
    pub fn subscribe_client(&mut self, channel: &String, subscriber: TcpStream, sub_id: &String, subscriptions: i16) -> Result<(), ChannelError> {
        match self.channels.get_mut(channel) {
            Some(chn) => {
                if chn.add_subscriber(sub_id, subscriber, subscriptions).is_err() {
                    return Err(ChannelError::SubscriptionNotFound);
                };
                Ok(())
            },
            None => self.create_channel(channel, subscriber, sub_id, subscriptions)
        }
    }

        /// Agrega al cliente a la lista de subscriptores del canal especificado y le envía un mensaje
    /// de éxito con el formato:
    /// ```
    /// 1) unsubscribe      // string literal "unsubscribe"
    /// 2) channel          // nombre del canal 
    /// 3) sub_count        // cantidad de subscripciones total del cliente
    /// ```
    /// En caso de que el canal no exista retorna `ChannelError::InvalidChannel`.
    pub fn unsubscribe_client(&mut self, channel: &String, client_id: &String, subscriptions: i16) -> Result<(), ChannelError> {
        match self.channels.get_mut(channel) {
            Some(chn) => {
                if chn.remove_subscriber(client_id, subscriptions).is_err() {
                    return Err(ChannelError::SubscriptionNotFound);
                };
                if !chn.has_subscribers() {
                    self.channels.remove(channel);
                }
                Ok(())
            },
            None => Err(ChannelError::InvalidChannel)
        }
    }

    /// Devuelve la cantidad de subscripciones de un cliente en particular.
    pub fn get_subscriptions_count(&self, sub_id: &String) -> i16 {
        let mut total = 0;
        for chn in self.channels.values() {
            if chn.is_subscribed(sub_id) {
                total += 1;
            }
        }
        total
    }
}

