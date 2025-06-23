use std::fmt;
#[derive(Debug, PartialEq)]

pub enum MicroserviceError {
    ChannelCreationError(String),
    ChannelBadMessage(String),
    ClientError,
    UnexpectedRedisResponse,
    RedisError(String),
}

impl fmt::Display for MicroserviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            MicroserviceError::ChannelCreationError(name) => format!("Error creating channel for document {}", name),
            MicroserviceError::ChannelBadMessage(name) => format!("Channel Bad Message: {}", name),
            MicroserviceError::ClientError => format!("Client Error"),
            MicroserviceError::UnexpectedRedisResponse => format!("Unexpected Redis Response"),
            MicroserviceError::RedisError(err) => format!("Redis Error: {}", err),
        };
        write!(f, "{}", message)
    }
}