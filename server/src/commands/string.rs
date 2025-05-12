pub mod string {
    use std::{collections::HashSet, i64, result};

    use protocol::serializer::Serializer;

    use crate::{commands::errors::CommandError, node::node::{HashData, Node}};
    
    
     //It searchs in the node for a key value, and if key exists and it's value has type HashData::List it returns the value inside
    //HashData::List wrapped in a Result.
    fn search_in_slot<'a>(node: &'a mut Node, key: &String) -> Result<&'a mut String, CommandError>{
        match node.get_element(key){
            Ok(value) => match value{
                                            HashData::Set(_) => return Err(CommandError::InvalidType),
                                            HashData::List(_) => return Err(CommandError::InvalidType),
                                            HashData::Text(string_val) => return Ok(string_val),
                                        },
            Err(_) => Err(CommandError::NoValueAssociated),                       
        }
    }

    fn search_in_slot_non_mutable<'a>(node: &'a Node, key: &String) -> Result<&'a String, CommandError>{
       match node.get_element_non_mut(key){
            Ok(value) => match value{
                                            HashData::Set(_) => return Err(CommandError::InvalidType),
                                            HashData::List(_) => return Err(CommandError::InvalidType),
                                            HashData::Text(string_val) => return Ok(string_val),
                                        },
            Err(_) => Err(CommandError::NoValueAssociated),                       
        }
    }

    pub fn append(node: &mut Node, mut args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        if args.len() != 2{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = args.remove(0);
        let mut exists = true;
        let mut new_string = String::new();
        let mut string = &mut new_string;
        match search_in_slot(node, &key){
            Ok(string_val) => string = string_val,
            Err(e) => match e{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => exists = false,
            },    
        };

        string.push_str(&args[0]);
        let string_len = string.len();
        if !exists {
            node.update_slot(key, HashData::Text(new_string));
        }
        let serializer = Serializer::new();
        return Ok(serializer.serialize_integer_from_usize(&string_len))
    }

    pub fn get(node: &mut Node, args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        if args.len() != 1{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        match search_in_slot(node, &args[0]){
            Ok(string_val) => Ok(serializer.serialize_bulk_string(string_val)),
            Err(e) => match e{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => return Ok(serializer.serialize_null_bulk_string_value()),
            },    
        }
    }
    
    pub fn getdel(node: &mut Node, args: Vec<String>) -> Result<Vec<u8>, CommandError>{    
        if args.len() != 1{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        let value_to_return = match search_in_slot(node, &args[0]){
            Ok(string_val) => serializer.serialize_bulk_string(string_val),
            Err(e) => return Ok(serializer.serialize_null_bulk_string_value()),
        };

        node.remove_element(&args[0]);

        Ok(value_to_return)
    }

    pub fn getrange(node: &mut Node, mut args: Vec<String>) -> Result<Vec<u8>, CommandError>{    
        if args.len() != 3{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let (key, start,end) = (args.remove(0), args.remove(0), args.remove(0));
        let mut start = match start.parse::<i32>(){
            Ok(result) => result,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };
        let mut end = match end.parse::<i32>(){
            Ok(result) => result,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };
        
        let serializer = Serializer::new();
        let string = match search_in_slot(node, &key){
            Ok(string_val) => string_val,
            Err(e) => return Ok(serializer.serialize_bulk_string("")),
        };
        let string_len: i32 = string.len().try_into().unwrap_or(0);
        
        match start < 0{
            true => {start = string_len + start;
            if start < 0{
                start = 0;
            }},
            false => (),
        };

        match end < 0{
            true => end = string_len + end,
            false => {if end >= string_len{
                end = string_len - 1;
            }},
        };
        let serializer = Serializer::new();
        if (start > end) || (start < 0 && end < 0) || (start > (string_len - 1)) {
            return Ok(serializer.serialize_bulk_string(""));
        } else {
            let start = <i32 as TryInto<usize>>::try_into(start).unwrap_or(0);
            let end = <i32 as TryInto<usize>>::try_into(end).unwrap_or(0);
            match string.get(start..(end+1)){
                Some(val) => return Ok(serializer.serialize_bulk_string(val)),
                None => Ok(serializer.serialize_bulk_string("")),
            }
        }
    }
}

#[cfg(test)]
mod test{
    use std::{collections::VecDeque, vec};
    use crate::{commands::errors::CommandError, node::node::{HashData, Node}};

    use super::string::*;
   

    #[test]
    fn test01_appends_create_new_hashdata() -> Result< (), CommandError>{
        let mut node = Node::new();
        let args = vec!["mykey".to_string(), "Hello".to_string()];

        let result = append(&mut node, args)?;
        let result_as_string = String::from_utf8_lossy(&result);
        
        let element = node.get_element_non_mut(&"mykey".to_string()).unwrap();
        assert_eq!(":5\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("Hello".to_string()));
        Ok(())
    }

    #[test]
    fn test02_appends_to_an_existing_key() -> Result< (), CommandError>{
        let mut node = Node::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut node, args_1);
        let args_2 = vec!["mykey".to_string(), " World".to_string()];
        let result = append(&mut node, args_2)?;


        let result_as_string = String::from_utf8_lossy(&result);
        
        let element = node.get_element_non_mut(&"mykey".to_string()).unwrap();
        assert_eq!(":11\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("Hello World".to_string()));

        Ok(())
    }
}
