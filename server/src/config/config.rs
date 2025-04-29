use std::{ fs::{read, File}, io::{BufRead, BufReader}, net::Ipv4Addr};
use crate::config::conf_errors::ConfigError;


pub struct Config{
    configuraciones: Vec<ConfigParameter>,
}

enum ConfigParameter{
    Port(usize),
    RequirePass(String),
    ReplicaOf{ip: Ipv4Addr, port: usize},
    MasterAuth(String),
}

impl Config{
    pub fn crear(config_path: &str) -> Result<Config, ConfigError>{
        let mut config = Config{
            configuraciones: Vec::new()
        };
        config.cargar_configuracion(config_path)?;
        Ok(config)
    }

    pub fn cargar_configuracion(&mut self, config_path: &str) -> Result<(), ConfigError>{
        let read_result = self.read_config(config_path);
        let buffer = match read_result{
            Ok(buffer) => buffer,
            Err(error) => return Err(error),
        };
        for line in buffer.lines().map_while(Result::ok){
            match line.find(' '){
                Some(value) => self.parse_conf(line.get(0..(value)), line.get((value+1)..))?,
                None => return Err(ConfigError::MissingWhitespace),
            }
        }
        Ok(()) 
    }

    pub fn read_config(&self, config_path: &str) -> Result<BufReader<File>, ConfigError> {
        let f: File = match File::open(config_path) {
            Ok(file) => file,
            Err(_) => return Err(ConfigError::ConfigPath),
        };
        let f = BufReader::new(f);
        Ok(f)
    }

    pub fn parse_conf(&mut self, conf_key: Option<&str>, conf_value: Option<&str>) -> Result<(), ConfigError>{
        if let Some(key_value) = conf_key{
            match key_value{
                "port" => if let Some(value) = conf_value{
                            match value.parse::<usize>(){
                                Ok(val) => self.configuraciones.push(ConfigParameter::Port(val)),
                                Err(_) => return Err(ConfigError::InvalidValue),
                            }
                        }else{ return Err(ConfigError::MissingValue)},
                "requirepass" => if let Some(pass_as_str) = conf_value{
                                    let password = self.analizar_password(pass_as_str)?;
                                    self.configuraciones.push(ConfigParameter::RequirePass(password))
                                }else{ return Err(ConfigError::MissingValue)},
                "replicaof" => if let Some(values) = conf_value{
                                let mut iter = values.split_ascii_whitespace();
                                let ip: Ipv4Addr;
                                let port: usize;
                                if let Some(ip_as_str) = iter.next(){
                                    ip = match ip_as_str.parse::<Ipv4Addr>(){
                                        Ok(ip) => ip,
                                        Err(_) => return Err(ConfigError::InvalidValue),
                                    }
                                }else{return Err(ConfigError::MissingValue)};
                                if let Some(port_as_str) = iter.next(){
                                    port = match port_as_str.parse::<usize>(){
                                        Ok(port) => port,
                                        Err(_) => return Err(ConfigError::InvalidValue),
                                    }
                                }else{return Err(ConfigError::MissingValue)}
                                self.configuraciones.push(ConfigParameter::ReplicaOf{ip, port});

                            }else{ return Err(ConfigError::MissingValue)},
                "masterauth" => if let Some(pass_as_str) = conf_value{
                                    let password = self.analizar_password(pass_as_str)?;
                                    self.configuraciones.push(ConfigParameter::MasterAuth(password))
                                }else{ return Err(ConfigError::MissingValue)},
                &_ => return Err(ConfigError::InvalidKeyword),
            }
        }
        Ok(())
    }

    fn analizar_password(&self, pass_as_str: &str) -> Result<String, ConfigError>{
        let mut password = String::from(pass_as_str);
        if password.find('"') == Some(0){
            password.remove(password.len()-1);
            password.remove(0);
        }
        Ok(password)
    }

    //font: https://www.geeksforgeeks.org/complete-tutorial-of-configuration-in-redis/
}