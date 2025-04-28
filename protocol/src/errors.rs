use std::fmt;
#[derive(Debug, PartialEq)]

pub enum ParserError {
    Incomplete,
    BadLength,
    InvalidCommand
}

impl fmt::Display for ForthError 
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result 
        let message = match self 
            ParserError::Incomplete => "Incomplete",
            ParserError::BadLength => "Bad Length",
            ParserError::InvalidCommand => "Invalid Command",
        ;
        write!(f, "{}", message)
    

