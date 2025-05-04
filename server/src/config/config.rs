use std::{fs::File, io::{BufRead, BufReader}, net::Ipv4Addr};
use crate::config::conf_errors::ConfigError;


/*
Instructions on config file:

*/

#[derive(Debug, PartialEq)]
pub struct Config{
    configuraciones: Vec<Vec<String>>,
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
            configuraciones: Vec::new()
        };
        config.cargar_configuracion(config_path)?;
        Ok(config)
    }

    pub fn get_for_server( &mut self, keyword: String) -> Vec<ConfigParameter>{
        let mut values_for_server: Vec<ConfigParameter> = Vec::new();
        let mut found: bool = false;
        for parameter in &self.configuraciones{
            if parameter[0] == keyword{
                self.parse_values(&keyword, parameter, &mut values_for_server);
                found = true;
            }
        }
        values_for_server
    }

    fn parse_values(&self, keyword: &String, parameter: &Vec<String>, values_parsed: &mut Vec<ConfigParameter>){
        for value in parameter{
            if value != keyword{
                match value.parse::<Ipv4Addr>(){
                    Ok(val) => values_parsed.push(ConfigParameter::ParamIpv4(val)),
                    Err(_) => match value.parse::<usize>(){
                        Ok(val) => values_parsed.push(ConfigParameter::ParamUsize(val)),
                        Err(_) => values_parsed.push(ConfigParameter::ParamString(value.to_string())),
                    },
                }
            }
        }
    }

    pub fn get_for_client(&mut self, array: Vec<String>) -> Result<String, ConfigError>{
        let mut get_values = String::new();
        let mut counter: usize = 1;

        for order in array{
            if order == "*"{
                get_values.push_str(&self.get_everything(&mut counter)?);
            }
            else if order.contains('*') && order.len() > 1{
                get_values.push_str(&self.get_keywords_with_condition(&order, &mut counter)?);
            }
            else{
                get_values.push_str(&self.get_value_and_key(&order, &mut counter)?);
            }
        }
        Ok(get_values)
        
    }

    fn get_everything(&mut self, counter: &mut usize) -> Result<String, ConfigError>{
        let mut string_for_client = String::new();
        for parameter in &self.configuraciones {
            string_for_client.push_str(&self.format_key_and_value(parameter, counter));     
        }
        Ok(string_for_client)
    }

    fn get_keywords_with_condition(&mut self, order: &String, counter: &mut usize) -> Result<String, ConfigError>{
        let mut value_for_client = String::new();
        let mut keyword_looked_for;
        let orders: Vec<&str> = order.split_terminator('*').collect();
        let iterator = &orders;
        for parameter in &self.configuraciones {
            keyword_looked_for = true;
            for pattern_to_match in iterator{
                if !parameter[0].contains(&(*pattern_to_match).to_string()){
                    keyword_looked_for = false;
                }
            }
            if keyword_looked_for{
                value_for_client.push_str(&self.format_key_and_value(parameter, counter))
            }
        }
        match !value_for_client.is_empty(){
            true => Ok(value_for_client),
            false => Err(ConfigError::InvalidKeyword),
        }
    }

    fn get_value_and_key(&mut self, order: &String, counter: &mut usize) -> Result<String, ConfigError>{
        let mut value_for_client = String::new();
        let mut found: bool = false;
        for parameter in &self.configuraciones{
            if &parameter[0] == order{
                value_for_client.push_str(&self.format_key_and_value(parameter, counter));
                found = true;
            }
        }
        match found{
            true => Ok(value_for_client),
            false => Err(ConfigError::InvalidKeyword),
        }
    }

    fn format_key_and_value(&self, parameter: &Vec<String>, counter: &mut usize) -> String{
        let mut formatted_string = String::new();
        formatted_string.push_str(&counter.to_string());
        formatted_string.push_str(") \"");
        *counter += 1;
        formatted_string.push_str(&parameter[0]);
        formatted_string.push_str("\"\n"); 
        formatted_string.push_str(&counter.to_string());
        formatted_string.push_str(") \""); 
        for val in parameter {
            if !formatted_string.contains(val) {
                formatted_string.push_str(val);
                formatted_string.push(' ');
            }
        }
        formatted_string.pop();
        formatted_string.push_str("\"\n");   
        *counter += 1;  
        formatted_string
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
        let mut vec: Vec<String> = Vec::new();
        if let Some(key_value) = conf_key{
            vec.push(key_value.to_string());
            self.parse_parameters(conf_value, &mut vec)?;
            self.configuraciones.push(vec);
        }else{
            return Err(ConfigError::MissingValue);
        }
        Ok(())
    }

    fn parse_parameters(&self, conf_value: Option<&str>, vector: &mut Vec<String>) -> Result<Vec<ConfigParameter>,ConfigError>{
        let mut vec: Vec<ConfigParameter> = Vec::new();
        if let Some(values) = conf_value{
            let iter = values.split_ascii_whitespace();
            for value in iter{
                match value.find('"') == Some(0){
                    true => {let mut string_value = String::from(value);
                            string_value.remove(string_value.len()-1);
                            string_value.remove(0);
                            vector.push(string_value)},
                    false => vector.push(value.to_string()),
                }
            }
        }else{
            return Err(ConfigError::MissingValue)
        }
        Ok(vec)
    }
    
    //font: https://www.geeksforgeeks.org/complete-tutorial-of-configuration-in-redis/
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use crate::config::{conf_errors::ConfigError, config::{Config, ConfigParameter}};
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
    fn test03_client_get_simple_usize(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("port_test".to_string());

        let result = config.get_for_client(vec_string).unwrap();

        assert_eq!("1) \"port_test\"\n2) \"6379\"\n", &result);
    }

    #[test]
    fn test04_client_get_simple_ipv4(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("ip_test".to_string());

        let result = config.get_for_client(vec_string).unwrap();

        assert_eq!("1) \"ip_test\"\n2) \"127.0.0.1\"\n", &result);
    }

    #[test]
    fn test05_client_get_simple_string(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("password_test".to_string());

        let result = config.get_for_client(vec_string).unwrap();

        assert_eq!("1) \"password_test\"\n2) \"pass_123456\"\n", &result);
    }

    #[test]
    fn test_06_client_get_key_with_multiple_values(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("replicaof".to_string());

        let result = config.get_for_client(vec_string).unwrap();

        assert_eq!("1) \"replicaof\"\n2) \"127.0.0.1 6379\"\n", &result);
    }

    #[test]
    fn test_07_client_get_invalid_keyword_returns_error(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("invalid_key".to_string());

        let result = config.get_for_client(vec_string);

        assert_eq!(result, Err(ConfigError::InvalidKeyword));
    }  

    #[test]
    fn test_08_client_get_multiple_keywords_with_matching_pattern(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("password_*".to_string());

        let string_result = config.get_for_client(vec_string).unwrap();

        assert_eq!("1) \"password_test\"\n2) \"pass_123456\"\n3) \"password_with_quotes_test\"\n4) \"pass_123456\"\n", string_result);
    }

    #[test]
    fn test_09_client_get_multiple_keyword_with_matching_pattern_and_simple_keyword(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("password_*".to_string());
        vec_string.push("port_test".to_string());

        let string_result = config.get_for_client(vec_string).unwrap();      

        assert_eq!("1) \"password_test\"\n2) \"pass_123456\"\n3) \"password_with_quotes_test\"\n4) \"pass_123456\"\n5) \"port_test\"\n6) \"6379\"\n", string_result);

    
    }

    #[test]
    fn test_10_client_get_everything(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push("*".to_string());

        let string_result = config.get_for_client(vec_string).unwrap();
        let result_as_vec: Vec<&str> = string_result.split('\n').collect();
        
        assert_eq!("1) \"port_test\"\n2) \"6379\"\n3) \"ip_test\"\n4) \"127.0.0.1\"\n5) \"password_test\"\n6) \"pass_123456\"\n7) \"password_with_quotes_test\"\n8) \"pass_123456\"\n9) \"replicaof\"\n10) \"127.0.0.1 6379\"\n", string_result);
    }

    #[test]
    fn test_11_server_get_usize(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();

        let vec_config = config.get_for_server("port_test".to_string());

        assert_eq!(ConfigParameter::ParamUsize(6379), vec_config[0]);
    }

    #[test]
    fn test_12_server_get_string(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();

        let vec_config = config.get_for_server("password_test".to_string());

        assert_eq!(ConfigParameter::ParamString("pass_123456".to_string()), vec_config[0]);
    }

    #[test]
    fn test_13_server_get_ip(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();

        let vec_config = config.get_for_server("ip_test".to_string());
        let localhost = Ipv4Addr::new(127, 0, 0, 1);

        assert_eq!(ConfigParameter::ParamIpv4(localhost), vec_config[0]);
    }

    #[test]
    fn test_14_server_get_with_multiple_values(){
        let path = "src/config/redis_test.config";
        let mut config = Config::build_config(path).unwrap();

        let vec_config = config.get_for_server("replicaof".to_string());
        let localhost = Ipv4Addr::new(127, 0, 0, 1);

        assert_eq!(ConfigParameter::ParamIpv4(localhost), vec_config[0]);
        assert_eq!(ConfigParameter::ParamUsize(6379), vec_config[1]);
    }

    
}