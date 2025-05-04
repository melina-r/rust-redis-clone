use std::{ collections::HashMap, fs::File, io::{BufRead, BufReader}, net::Ipv4Addr};
use crate::config::conf_errors::ConfigError;


/*
Instructions on config file:

*/

#[derive(Debug, PartialEq)]
pub struct Config{
    configuraciones: HashMap<String, Vec<ConfigParameter>>,
}

#[derive(Debug, PartialEq)]
enum ConfigParameter{
    ParamIpv4(Ipv4Addr),
    ParamString(String),
    ParamUsize(usize),
}

impl ConfigParameter{
    fn to_string(&self) -> String{
        match self{
            ConfigParameter::ParamIpv4(val) => val.to_string(),
            ConfigParameter::ParamString(val) => val.to_string(),
            ConfigParameter::ParamUsize(val) => val.to_string(),
        }
    }
}

impl Config{
    pub fn build_config(config_path: &str) -> Result<Config, ConfigError>{
        let mut config = Config{
            configuraciones: HashMap::new()
        };
        config.cargar_configuracion(config_path)?;
        Ok(config)
    }

    pub fn get(&mut self, array: Vec<String>) -> Result<String, ConfigError>{
        let mut get_values = String::new();
        for order in array{
            if order == "*"{
                get_values.push_str(&self.get_everything()?);
            }
            else if order.contains('*') && order.len() > 1{
                get_values.push_str(&self.get_keywords_with_condition(&order)?);
            }
            else if self.configuraciones.contains_key(&order){
                get_values.push_str(&self.get_value_and_key(&order)?);
            }
            else{
                return Err(ConfigError::InvalidKeyword);
            }
        }
        get_values.pop();
        Ok(get_values)
        
    }

    fn get_everything(&mut self) -> Result<String, ConfigError>{
        let mut value_as_string = String::new();
        for key in self.configuraciones.keys() {
            value_as_string.push_str(key.as_str());
            value_as_string.push('\n');
            if let Some(value) = self.configuraciones.get(key){
                for val in value {
                    value_as_string.push_str(&val.to_string());
                    value_as_string.push(' ');
                }
                value_as_string.pop();
                value_as_string.push('\n');            
            }
        }
        Ok(value_as_string)
    }

    fn get_keywords_with_condition(&mut self, order: &String) -> Result<String, ConfigError>{
        let mut value_as_string = String::new();
        let mut keyword_looked_for;
        let orders: Vec<&str> = order.split_terminator('*').collect();
        let iterator = &orders;
        for key in self.configuraciones.keys() {
            keyword_looked_for = true;
            for pattern_to_match in iterator{
                if !key.contains(&(*pattern_to_match).to_string()){
                    keyword_looked_for = false;
                }
            }
            if keyword_looked_for{
                value_as_string.push_str(key);
                value_as_string.push('\n');
                if let Some(value) = self.configuraciones.get(key){
                    for val in value {
                        value_as_string.push_str(&val.to_string());
                        value_as_string.push(' ');
                    }
                    value_as_string.pop();
                    value_as_string.push('\n');
                }
            }
        }
        Ok(value_as_string)
    }

    fn get_value_and_key(&mut self, order: &String) -> Result<String, ConfigError>{
        let mut value_as_string = String::from(order);
        value_as_string.push('\n');
        if let Some(value) = self.configuraciones.get_mut(order){
            for val in value {
                value_as_string.push_str(&val.to_string());
                value_as_string.push(' ');
            }
            value_as_string.pop();
            value_as_string.push('\n');
        }else{
            return Err(ConfigError::InvalidKeyword)
        }
        Ok(value_as_string)
    }

    fn cargar_configuracion(&mut self, config_path: &str) -> Result<(), ConfigError>{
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

    fn read_config(&self, config_path: &str) -> Result<BufReader<File>, ConfigError> {
        let f: File = match File::open(config_path) {
            Ok(file) => file,
            Err(_) => return Err(ConfigError::ConfigPath),
        };
        let f = BufReader::new(f);
        Ok(f)
    }

    fn parse_conf(&mut self, conf_key: Option<&str>, conf_value: Option<&str>) -> Result<(), ConfigError>{
        if let Some(key_value) = conf_key{
            let vec_parameters = self.parse_parameters(conf_value)?;
            self.configuraciones.insert(key_value.to_string(), vec_parameters);
        }else{
            return Err(ConfigError::MissingValue);
        }
        Ok(())
    }

    fn parse_parameters(&self, conf_value: Option<&str>) -> Result<Vec<ConfigParameter>,ConfigError>{
        let mut vec: Vec<ConfigParameter> = Vec::new();
        if let Some(values) = conf_value{
            let iter = values.split_ascii_whitespace();
            for value in iter{
                match value.parse::<Ipv4Addr>(){
                    Ok(val) => vec.push(ConfigParameter::ParamIpv4(val)),
                    Err(_) => match value.parse::<usize>(){
                        Ok(val) => vec.push(ConfigParameter::ParamUsize(val)),
                        Err(_) => vec.push(ConfigParameter::ParamString(self.check_quotes(value))),
                    }
                }
            }
        }else{
            return Err(ConfigError::MissingValue)
        }
        Ok(vec)
    }

    fn check_quotes(&self, string_to_check: &str) -> String{
        let mut string_value = String::from(string_to_check);
        if string_value.find('"') == Some(0){
            string_value.remove(string_to_check.len()-1);
            string_value.remove(0);
        }
        string_value
    }
    
    //font: https://www.geeksforgeeks.org/complete-tutorial-of-configuration-in-redis/
}

#[cfg(test)]
mod tests {
    use crate::config::{conf_errors::ConfigError, config::Config};
    #[test]
    fn test01_instantiate_with_incorrect_path_returns_error(){
        let path = "invalid_path";

        let config = Config::build_config(path);
        
        assert_eq!(config, Err(ConfigError::ConfigPath));
    }

    #[test]
    fn test02_instantiate_with_correct_path(){
        let path = "src/config/redis_test.config";

        let config = Config::build_config(path);
        
        assert!(config.is_ok());
    }

    #[test]
    fn test03_get_simple_usize(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("port_test".to_string());

        let result = config.get(vec_string).unwrap();

        assert_eq!("port_test\n6379", &result);
    }

    #[test]
    fn test04_get_simple_ipv4(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("ip_test".to_string());

        let result = config.get(vec_string).unwrap();

        assert_eq!("ip_test\n127.0.0.1", &result);
    }

    #[test]
    fn test05_get_simple_string(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("password_test".to_string());

        let result = config.get(vec_string).unwrap();

        assert_eq!("password_test\npass_123456", &result);
    }

    #[test]
    fn test_06_get_key_with_multiple_values(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("replicaof".to_string());

        let result = config.get(vec_string).unwrap();

        assert_eq!("replicaof\n127.0.0.1 6379", &result);
    }

    #[test]
    fn test_07_get_invalid_keyword_returns_error(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("invalid_key".to_string());

        let result = config.get(vec_string);

        assert_eq!(result, Err(ConfigError::InvalidKeyword));
    }  

    #[test]
    fn test_08_get_multiple_keywords_with_matching_pattern(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("password_*".to_string());

        let string_result = config.get(vec_string).unwrap();
        let result_as_vec: Vec<&str> = string_result.split('\n').collect();
        
        assert!(result_as_vec.contains(&"password_with_quotes_test"));
        assert!(result_as_vec.contains(&"pass_123456"));
        assert!(result_as_vec.contains(&"password_test"));
    }

    #[test]
    fn test_09_get_multiple_keyword_with_matching_pattern_and_simple_keyword(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("password_*".to_string());
        vec_string.push("port_test".to_string());

        let string_result = config.get(vec_string).unwrap();
        let result_as_vec: Vec<&str> = string_result.split('\n').collect();
        
        assert!(result_as_vec.contains(&"password_with_quotes_test"));
        assert!(result_as_vec.contains(&"pass_123456"));
        assert!(result_as_vec.contains(&"password_test"));
        assert!(result_as_vec.contains(&"port_test"));
        assert!(result_as_vec.contains(&"6379"));
    
    }

    #[test]
    fn test_10_get_everything(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("*".to_string());

        let string_result = config.get(vec_string).unwrap();
        let result_as_vec: Vec<&str> = string_result.split('\n').collect();
        
        assert!(result_as_vec.contains(&"password_with_quotes_test"));
        assert!(result_as_vec.contains(&"pass_123456"));
        assert!(result_as_vec.contains(&"password_test"));
        assert!(result_as_vec.contains(&"port_test"));
        assert!(result_as_vec.contains(&"ip_test"));
        assert!(result_as_vec.contains(&"6379"));
        assert!(result_as_vec.contains(&"127.0.0.1"));
        assert!(result_as_vec.contains(&"replicaof"));
        assert!(result_as_vec.contains(&"127.0.0.1 6379"));
    }

    
}