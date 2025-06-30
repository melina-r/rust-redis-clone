use std::fmt;

#[derive(Debug, PartialEq)]

pub enum CommandError {
    InvalidType,
    ListOutOfBounds,
    NoValueAssociated,
    InvalidArrayStringSize,
    InvalidArrayStringValue,
    InvalidCommand,
    InvalidAdress,
    InvalidNodeClusterMessage, //para cuando un nodo mando un mensaje inesperado
    MovedError(u16, String),
}

impl fmt::Display for CommandError {

    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            CommandError::InvalidType => {
                "WRONGTYPE Operation against a key holding the wrong kind of value"
            }
            CommandError::NoValueAssociated => "No Value Associated to Keyword",
            CommandError::InvalidArrayStringSize => "ERR wrong number of arguments for command",
            CommandError::InvalidArrayStringValue => "value is not an integer or out of range",
            CommandError::ListOutOfBounds => "Index Out Of Bounds",
            CommandError::InvalidCommand => "Invalid Command",
            CommandError::InvalidAdress => "Invalid Address",
            CommandError::InvalidNodeClusterMessage => "Invalid Message received from node",
            CommandError::MovedError(hashslot_position, ip_port) => {
                let message = format!("-MOVED {} {}", hashslot_position, ip_port);
                return write!(f, "{}", message);
            }
        };
        write!(f, "{}", message)
    }
}
