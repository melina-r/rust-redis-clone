use std::collections::VecDeque;
use std::process::Command;
use crate::commands::errors::CommandError;
use crate::node::node::{Node, HashData};
pub struct ListCommands{}

impl ListCommands{
    pub fn new() -> ListCommands{
        ListCommands{}
    }

    pub fn search_in_slot<'a>(&self, node: &'a mut Node, key: &String) -> Result<&'a mut VecDeque<String>, CommandError>{
        match node.get_element(key){
            Ok(value) => match value{
                                            HashData::List(list_val) => return Ok(list_val),
                                            HashData::Set(_) => return Err(CommandError::InvalidType),
                                            HashData::Text(_) => return Err(CommandError::InvalidType),
                                        },
            Err(_) => Err(CommandError::NoValueAssociated),                       
        }
    }

    //Insert all the specified values at the head of the list stored at key. 
    //If key does not exist, it is created as empty list before performing the push operations. 
    //When key holds a value that is not a list, an error is returned. Returns the length of the list after the push operation. 
    pub fn lpush(&self, node: &mut Node, mut elements: Vec<String>) -> Result<usize,CommandError,>{
        if elements.len() < 2{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let mut new_list: VecDeque<String> = VecDeque::new();
        let mut list= &mut new_list;
        let key = elements.remove(0);
        let mut exists = true;
        match self.search_in_slot(node, &key){
            Ok(val_list) => list = val_list,
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => exists = false,
                _ => return Err(CommandError::InvalidType),
            }
        }
        for element in elements{
            list.push_front(element);
        }
        let list_len = list.len();
        if !exists{
            node.update_slot(key, HashData::List(new_list));
        }
        Ok(list_len)   
    }

    //Insert all the specified values at the tail of the list stored at key. 
    //If key does not exist, it is created as empty list before performing the push operations. 
    //When key holds a value that is not a list, an error is returned. Returns the length of the list after the push operation. 
    pub fn rpush(&self, node: &mut Node, mut elements: Vec<String>) -> Result<usize,CommandError>{
        if elements.len() < 2{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let mut new_list: VecDeque<String> = VecDeque::new();
        let mut list= &mut new_list;
        let key = elements.remove(0);
        let mut exists = true;
        match self.search_in_slot(node, &key){
            Ok(val_list) => list = val_list,
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => exists = false,
                _ => return Err(CommandError::InvalidType),
            }
        }
        for element in elements{
            list.push_back(element);
        }
        let list_len = list.len();
        if !exists{
            node.update_slot(key, HashData::List(new_list));
        }
        Ok(list_len)   
    }

    //Returns the length of the list stored at key. If key does not exist, it is interpreted as an
    // empty list and 0 is returned. An error is returned when the value stored at key is not a list.
    pub fn llen(&self, node: &mut Node, mut elements: Vec<String>) -> Result<usize, CommandError>{
        if elements.is_empty(){
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        match self.search_in_slot(node, &key){
            Ok(val_list) => Ok(val_list.len()),
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => Ok(0),
                _ => Err(CommandError::InvalidType),
            }
        }
    }
    //Sets the list element at index to element. 
    //An error is returned for out of range indexes.
    //Returns "OK" if everything goes okay.
    pub fn lset(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String, CommandError>{
        if elements.len() != 3{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let mut index = match elements.remove(0).parse::<i32>(){
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };        
        let value = elements.remove(0);        

        match self.search_in_slot(node, &key){
            Ok(val_list) => 
                {match index < 0{
                    true => {let mut position = val_list.len();
                        while index != 0{
                            if position == 0{
                                return Err(CommandError::ListOutOfBounds);
                            }
                            position -= 1;
                            index += 1;
                        }
                        val_list[position] = value;
                    },
                    false => {let position: usize;
                        match index.try_into(){
                            Ok(val) => position = val,
                            Err(_) => return Err(CommandError::ListOutOfBounds),
                        };
                        match position >= val_list.len(){
                            true => return Err(CommandError::ListOutOfBounds),
                            false => val_list[position] = value,
                        }
                    },
                };
            },
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => return Err(CommandError::NoValueAssociated),
                _ => return Err(CommandError::InvalidType),
            }
        }
        Ok("OK".to_string())
    }

}

#[cfg(test)]
mod test{
    use std::{collections::VecDeque, vec};
    use crate::{commands::errors::CommandError, node::node::{HashData, Node}};
    use super::ListCommands;

    
    #[test]
    fn test01_rpush_creates_new_list_and_push(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        
        assert_eq!(Err(()), node.get_element(&"Herramientas".to_string()));

        let _ = list_comm.rpush(&mut node, elements);
        
        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_referencing = val;
            }
            Err(_) => (),
        }

        let mut result: VecDeque<String> = VecDeque::new();
        result.push_back("pala".to_string());
        result.push_back("martillo".to_string());
        result.push_back("destornillador".to_string());

        assert_eq!(result, *list_referencing);

    }

    #[test]
    fn test02_rpush_used_twice_times(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        
        assert_eq!(Err(()), node.get_element(&"Herramientas".to_string()));

        let _ = list_comm.rpush(&mut node, elements);
        
        let more_elements: Vec<String> = vec!["Herramientas".to_string(), "pinza".to_string(), "llave_inglesa".to_string()];
        let _ = list_comm.rpush(&mut node, more_elements);
        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_referencing = val;
            }
            Err(_) => (),
        }

        let mut result: VecDeque<String> = VecDeque::new();
        result.push_back("pala".to_string());
        result.push_back("martillo".to_string());
        result.push_back("destornillador".to_string());
        result.push_back("pinza".to_string());
        result.push_back("llave_inglesa".to_string());


        assert_eq!(result, *list_referencing);

    }

    #[test]
    fn test03_lpush_creates_new_list_and_push(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        
        assert_eq!(Err(()), node.get_element(&"Herramientas".to_string()));

        let _ = list_comm.lpush(&mut node, elements);
        
        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_referencing = val;
            }
            Err(_) => (),
        }

        let mut result: VecDeque<String> = VecDeque::new();
        result.push_back("destornillador".to_string());
        result.push_back("martillo".to_string());
        result.push_back("pala".to_string());

        assert_eq!(result, *list_referencing);

    }

    #[test]
    fn test04_lpush_used_twice_times(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        
        assert_eq!(Err(()), node.get_element(&"Herramientas".to_string()));

        let _ = list_comm.lpush(&mut node, elements);
        
        let more_elements: Vec<String> = vec!["Herramientas".to_string(), "pinza".to_string(), "llave_inglesa".to_string()];
        let _ = list_comm.lpush(&mut node, more_elements);
        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_referencing = val;
            }
            Err(_) => (),
        }

        let mut result: VecDeque<String> = VecDeque::new();
        result.push_back("llave_inglesa".to_string());
        result.push_back("pinza".to_string());
        result.push_back("destornillador".to_string());
        result.push_back("martillo".to_string());
        result.push_back("pala".to_string());


        assert_eq!(result, *list_referencing);
    }

    #[test]
    fn test05_llen_non_existing_key_returns_0(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let key_searched = vec!["Herramientas".to_string()];
        
        let result = list_comm.llen(&mut node, key_searched);

        assert_eq!(Ok(0), result);
    }

    #[test]
    fn test06_llen_returns_list_size(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let key_and_elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.lpush(&mut node, key_and_elements);

        let key_searched = vec!["Herramientas".to_string()];
        let result = list_comm.llen(&mut node, key_searched);

        assert_eq!(Ok(3), result);
    }

    #[test]
    fn test07_lset_with_positive_index(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let set_message: Vec<String> = vec!["Herramientas".to_string(),"2".to_string(), "llave_allen".to_string()];
        let _ = list_comm.lset(&mut node, set_message);

        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_referencing = val;
            }
            Err(_) => (),
        }

        let mut result: VecDeque<String> = VecDeque::new();
        result.push_back("pala".to_string());
        result.push_back("martillo".to_string());
        result.push_back("llave_allen".to_string());

        assert_eq!(result, *list_referencing);

    }

    #[test]
    fn test08_lset_with_negative_index(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let set_message: Vec<String> = vec!["Herramientas".to_string(),"-2".to_string(), "llave_allen".to_string()];
        let _ = list_comm.lset(&mut node, set_message);

        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_referencing = val;
            }
            Err(_) => (),
        }

        let mut result: VecDeque<String> = VecDeque::new();
        result.push_back("pala".to_string());
        result.push_back("llave_allen".to_string());
        result.push_back("destornillador".to_string());

        assert_eq!(result, *list_referencing);

    }

    #[test]
    fn test09_lset_with_positive_index_throw_out_of_bounds(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let set_message: Vec<String> = vec!["Herramientas".to_string(),"3".to_string(), "llave_allen".to_string()];
        let result = list_comm.lset(&mut node, set_message);

        assert_eq!(result, Err(CommandError::ListOutOfBounds));

    }

    #[test]
    fn test10_lset_with_negative_index_throw_out_of_bounds(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let set_message: Vec<String> = vec!["Herramientas".to_string(),"-4".to_string(), "llave_allen".to_string()];
        let result = list_comm.lset(&mut node, set_message);

        assert_eq!(result, Err(CommandError::ListOutOfBounds));

    }
}