use std::{collections::HashMap, net::TcpStream};

use crate::{channel::Channel, errors::ChannelError};

#[derive(Default)]
pub struct ChannelController {
    pub channels: HashMap<String, Channel>,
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
    fn create_channel(
        &mut self,
        name: &String,
        subscriber: TcpStream,
        sub_id: &String,
        subscriptions: i16,
    ) -> Result<(), ChannelError> {
        let mut channel = Channel::new(name);
        if channel
            .add_subscriber(sub_id, subscriber, subscriptions)
            .is_err()
        {
            println!("error al agregar el subscriptor.")
        };
        self.channels.insert(name.to_string(), channel);
        Ok(())
    }

    pub fn publish_message(&self, channel: &String, message: String) -> Result<(), std::io::Error> {
        if let Some(chn) = self.channels.get(channel) {
            chn.publish_message(message)?
        }

        Ok(())
    }

    pub fn subscribe_client(
        &mut self,
        channel: &String,
        subscriber: TcpStream,
        sub_id: &String,
        subscriptions: i16,
    ) -> Result<(), ChannelError> {
        match self.channels.get_mut(channel) {
            Some(chn) => {
                if chn
                    .add_subscriber(sub_id, subscriber, subscriptions)
                    .is_err()
                {
                    return Err(ChannelError::SubscriptionNotFound);
                };
                Ok(())
            }
            None => self.create_channel(channel, subscriber, sub_id, subscriptions),
        }
    }

    pub fn unsubscribe_client(
        &mut self,
        channel: &String,
        client_id: &String,
        subscriptions: i16,
    ) -> Result<(), ChannelError> {
        match self.channels.get_mut(channel) {
            Some(chn) => {
                if chn.remove_subscriber(client_id, subscriptions).is_err() {
                    return Err(ChannelError::SubscriptionNotFound);
                };
                if !chn.has_subscribers() {
                    self.channels.remove(channel);
                }
                Ok(())
            }
            None => Err(ChannelError::InvalidChannel),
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
