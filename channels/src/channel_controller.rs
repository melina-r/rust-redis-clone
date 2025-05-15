use std::{collections::HashMap, net::TcpStream};

use crate::{channel::Channel, errors::ChannelError};

#[derive(Default)]
pub struct ChannelController {
    channels: HashMap<String, Channel>
}

impl ChannelController {
    pub fn new() -> ChannelController {
        let channels = HashMap::new(); 
        ChannelController { channels }
    }

    fn create_channel(&mut self, name: &String, subscriber: TcpStream, sub_id: &String, subscriptions: i16) -> Result<(), ChannelError>{
        let mut channel = Channel::new(name);
        if channel.add_subscriber(sub_id, subscriber, subscriptions).is_err() {
            println!("error al agregar el subscriptor.")
        };
        self.channels.insert(name.to_string(), channel);
        Ok(())
    }

    pub fn publish_message(&self, channel: &String, message: String) -> Result<(), std::io::Error>{
        if let Some(chn) = self.channels.get(channel) {
            chn.publish_message(message)?
        }

        Ok(())
    }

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

