use std::fmt;
#[derive(Debug, PartialEq)]

pub enum ParserError {
    Incomplete,
    BadLength,
    InvalidCommand,
    InvalidType,
}

impl fmt::Display for ParserError { 
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { 
        let message = match self {
            ParserError::Incomplete => "Incomplete",
            ParserError::BadLength => "Bad Length",
            ParserError::InvalidCommand => "Invalid Command",
            ParserError::InvalidType => "Invalid Type",
        };
        write!(f, "{}", message)
    }
}

