use std::fmt;

#[derive(Debug)]
pub enum ChannelError {
    InvalidSubId,
    InvalidChannel,
    SubscriptionNotFound
}

impl fmt::Display for ChannelError { 
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { 
        let message = match self {
            ChannelError::InvalidSubId => "Could not get client ID",
            ChannelError::InvalidChannel => "Channel not found",
            ChannelError::SubscriptionNotFound => "No subscription was found."
        };
        write!(f, "{}", message)
    }
}

impl std::error::Error for ChannelError {}

impl From<ChannelError> for std::io::Error {
    fn from(err: ChannelError) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::Other, err)
    }
}
