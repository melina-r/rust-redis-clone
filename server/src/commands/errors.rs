use std::fmt;

#[derive(Debug, PartialEq)]

pub enum CommandError {
    InvalidType, 
    ListOutOfBounds,
    NoValueAssociated,
    InvalidArrayStringSize,
    InvalidArrayStringValue,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result{
        let message = match self {
            CommandError::InvalidType => "Invalid Type",
            CommandError::NoValueAssociated => "No Value Associated to Keyword", 
            CommandError::InvalidArrayStringSize => "ArrayStringSize Invalid",
            CommandError::InvalidArrayStringValue  => "ArrayStringValue Invalid",
            CommandError::ListOutOfBounds => "Index Out Of Bounds", 

        }; 
        write!(f, "{}", message)
    }
}