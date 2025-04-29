use std::fmt;

#[derive(Debug, PartialEq)]

pub enum ConfigError {
    ConfigPath, 
    MissingWhitespace,
    MissingValue,
    InvalidKeyword,
    InvalidValue,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result{
        let message = match self {
            ConfigError::ConfigPath => "Config Path Unreachable",
            ConfigError::MissingWhitespace => "Missing Whitespace between instruction and value", 
            ConfigError::MissingValue => "Missing Value",
            ConfigError::InvalidKeyword => "Invalid Command",
            ConfigError::InvalidValue => "Invalid Value",
        }; 
        write!(f, "{}", message)
    }
}
    