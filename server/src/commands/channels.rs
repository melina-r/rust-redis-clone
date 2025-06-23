#[allow(dead_code)]
pub mod channel {
    use std::{net::TcpStream, sync::MutexGuard};

    use channels::channel_controller::ChannelController;

    use crate::commands::errors::CommandError;

    pub fn publish_message(
        data: Vec<String>,
        controller: MutexGuard<'_, ChannelController>,
    ) -> Result<(), CommandError> {
        if data.len() < 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let channel = &data[0];
        let message = data[1..].join(" ");
        if controller.publish_message(channel, message).is_err() {
            println!("hubo un error al enviar mensaje");
            return Err(CommandError::InvalidCommand);
        };
        Ok(())
    }

    pub fn subscribe(
        data: Vec<String>,
        mut controller: MutexGuard<'_, ChannelController>,
        stream: &mut TcpStream,
        id: &String,
    ) -> Result<(), CommandError> {
        if data.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let channel = &data[0];
        let subscriptions_count = controller.get_subscriptions_count(id);
        let tcp = match stream.try_clone() {
            Ok(value) => value,
            Err(_) => return Err(CommandError::NoValueAssociated),
        };
        if controller
            .subscribe_client(channel, tcp, id, subscriptions_count)
            .is_err()
        {
            println!("hubo un error al subscribir al cliente: {}", id);
            return Err(CommandError::InvalidCommand);
        };
        Ok(())
    }

    pub fn unsubscribe(
        data: Vec<String>,
        mut controller: MutexGuard<'_, ChannelController>,
        id: &String,
    ) -> Result<(), CommandError> {
        if data.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let channel = &data[0];
        let subscriptions_count = controller.get_subscriptions_count(id);

        if controller
            .unsubscribe_client(channel, id, subscriptions_count)
            .is_err()
        {
            println!("hubo un error al desubscribir al cliente: {}", id);
            return Err(CommandError::InvalidCommand);
        };
        Ok(())
    }

    pub fn unsubscribe_for_all(
        mut controller: MutexGuard<'_, ChannelController>,
        id: &String,
    ) -> Result<(), CommandError> {
        let subscriptions_count = controller.get_subscriptions_count(id);

        for channel in controller.channels.values_mut() {
            if channel.is_subscribed(id){
                if channel
                    .remove_subscriber(id, subscriptions_count)
                    .is_err()
                {
                    println!("hubo un error al desubscribir al cliente: {}", id);
                    return Err(CommandError::InvalidCommand);
                };
            }
        }
        Ok(())
    }
}
