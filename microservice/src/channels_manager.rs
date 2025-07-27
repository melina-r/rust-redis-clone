


use client::client::Client;

pub struct ChannelsManager {
    pub client: Client,
    subscribed_channels: Vec<String>
}

impl ChannelsManager {

    pub fn new(address: String) -> Result<Self, &'static str> {
        let client = Client::new(&address).ok_or("Fallo conexion a canales")?; //TODO: cambiar
        Ok(ChannelsManager {
            client,
            subscribed_channels: Vec::new()
        })
    }

}