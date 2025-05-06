use std::collections::VecDeque;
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
    pub fn lpush(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String,CommandError,>{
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
        Ok(self.parse_usize_resp(list_len))   
    }

    //Insert all the specified values at the tail of the list stored at key. 
    //If key does not exist, it is created as empty list before performing the push operations. 
    //When key holds a value that is not a list, an error is returned. Returns the length of the list after the push operation. 
    pub fn rpush(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String,CommandError>{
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
        Ok(self.parse_usize_resp(list_len))   
    }

    //Returns the length of the list stored at key. If key does not exist, it is interpreted as an
    // empty list and 0 is returned. An error is returned when the value stored at key is not a list.
    pub fn llen(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String, CommandError>{
        if elements.is_empty(){
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        match self.search_in_slot(node, &key){
            Ok(val_list) => Ok(self.parse_usize_resp(val_list.len())),
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => Ok(self.parse_usize_resp(0)),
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
        Ok("+OK\r\n".to_string())
    }

    //Removes and returns the first elements of the list stored at key.
    //By default, the command pops a single element from the beginning of the list. When provided with the optional count argument, 
    //the reply will consist of up to count elements, depending on the list's length.
    pub fn lpop(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String, CommandError>{
        if elements.len() == 0{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);

        let list = match self.search_in_slot(node, &key){
            Ok(val_list) => val_list,
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => return Ok("$-1\r\n".to_string()),
                _ => return Err(CommandError::InvalidType),
            }
        };

        if elements.is_empty(){
            if let Some(val) = list.pop_front(){
                return Ok(self.parse_to_bulk_string_resp(&val))
            }else{
                return Ok("$-1\r\n".to_string())
            }
        };
        
        let size = match elements.remove(0).parse::<usize>(){
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };

        let mut values: VecDeque<String> = VecDeque::new();
        for _n in 0..size{
            if let Some(val) = list.pop_front(){
                values.push_back(val);
            }
        }
        Ok(self.parse_array_resp(values, size))
    }

    //Removes and returns the first elements of the list stored at key.
    //By default, the command pops a single element from the beginning of the list. When provided with the optional count argument, 
    //the reply will consist of up to count elements, depending on the list's length.
    pub fn rpop(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String, CommandError>{
        if elements.len() == 0{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);

        let list = match self.search_in_slot(node, &key){
            Ok(val_list) => val_list,
            Err(comm_err) => match comm_err{
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => return Ok("$-1\r\n".to_string()),
                _ => return Err(CommandError::InvalidType),
            }
        };

        if elements.is_empty() {
            if let Some(val) = list.pop_back(){
                return Ok(self.parse_to_bulk_string_resp(&val))
            }else{
                return Ok("$-1\r\n".to_string())
            }
        };
        
        let size = match elements.remove(0).parse::<usize>(){
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };

        let mut values: VecDeque<String> = VecDeque::new();
        for _n in 0..size{
            if let Some(val) = list.pop_back(){
                values.push_back(val);
            }
        }
        Ok(self.parse_array_resp(values, size))
    }

    //Atomically returns and removes the first/last element (head/tail depending on the wherefrom argument) of the list stored at source, 
    //and pushes the element at the first/last element (head/tail depending on the whereto argument) of the list stored at destination.
    //Return a bulk string with the poped element or nil if the list is empty.
    fn lmove(&self, node: &mut Node, mut elements: Vec<String>) -> Result<String, CommandError>{
        if elements.len() != 4{
            return Err(CommandError::InvalidArrayStringSize);
        }

        let source_list= elements.remove(0);
        let destination_list = elements.remove(0);
        let position_source = elements.remove(0);
        let position_destination = elements.remove(0);
        
        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push(source_list);

        let result = match position_source.as_str() {
            "RIGHT" => self.rpop(node, vec_string),
            "LEFT" => self.lpop(node, vec_string),
            &_ => return Err(CommandError::InvalidArrayStringValue),
        };

        let mut poped_value = result?;

        let value_string = match self.parse_bulk_string_to_string(& mut poped_value){
            Ok(val) => val,
            Err(val) => return Ok(val),
        };

        let mut vec_string: Vec<String> = Vec::new();
        vec_string.push(destination_list);
        vec_string.push(value_string);

        let _ = match position_destination.as_str() {
            "RIGHT" => self.rpush(node, vec_string),
            "LEFT" => self.lpush(node, vec_string),
            &_ => return Err(CommandError::InvalidArrayStringValue),
        };
    
        Ok(poped_value)

    }

    fn parse_bulk_string_to_string(&self, bulk_string: &String) -> Result<String, String>{
        let nil_value = String::from("$-1\r\n");
        let mut string = String::from(bulk_string);

        if string == nil_value{
            return Err(nil_value)
        }else{
            let mut offset = bulk_string.find('\n').unwrap_or(string.len());
            string.replace_range(..(offset+1), "");
            offset = string.find('\n').unwrap_or(string.len());
            string.replace_range((offset-1).., "");
            Ok(string)
        }


    }

    fn parse_to_bulk_string_resp(&self, value: &String) -> String{
        let size = value.len();
        
        let mut value_as_bulk = String::from('$');
        value_as_bulk.push_str(size.to_string().as_str());
        value_as_bulk.push_str("\r\n");
        value_as_bulk.push_str(value.as_str());
        value_as_bulk.push_str("\r\n");

        value_as_bulk
    }

    fn parse_usize_resp(&self, value: usize) -> String{
        let mut result = String::from(':');
        result.push_str(value.to_string().as_str());
        result.push_str("\r\n");
        result
    }

    fn parse_array_resp(&self, mut values: VecDeque<String>, size: usize) -> String{
        let mut result = String::from('*');
        result.push_str(size.to_string().as_str());
        result.push_str("\r\n");
        for _n in 0..size{
            if let Some(val) = values.pop_front(){
                result.push_str(self.parse_to_bulk_string_resp(&val).as_str())
            }else{
                result.push_str("$-1\r\n")
            }
        }
        result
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

        assert_eq!(Ok(":0\r\n".to_string()), result);
    }

    #[test]
    fn test06_llen_returns_list_size(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let key_and_elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.lpush(&mut node, key_and_elements);

        let key_searched = vec!["Herramientas".to_string()];
        let result = list_comm.llen(&mut node, key_searched);

        assert_eq!(Ok(":3\r\n".to_string()), result);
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

    #[test]
    fn test11_lpop_without_count_returns_bulk_string(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let pop_message: Vec<String> = vec!["Herramientas".to_string()];

        let result = list_comm.lpop(&mut node, pop_message);

        assert_eq!(result, Ok("$4\r\npala\r\n".to_string()));

    }

    #[test]
    fn test12_lpop_count_2_elements_returns_bulk_string(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = list_comm.lpop(&mut node, pop_message);

        assert_eq!(result, Ok("*2\r\n$4\r\npala\r\n$8\r\nmartillo\r\n".to_string()));

    }

    #[test]
    fn test13_lpop_returns_nil_bulk_if_key_invalid(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();

        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = list_comm.lpop(&mut node, pop_message);

        assert_eq!(result, Ok("$-1\r\n".to_string()));
    }

    #[test]
    fn test14_rpop_without_count_returns_bulk_string(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let pop_message: Vec<String> = vec!["Herramientas".to_string()];

        let result = list_comm.rpop(&mut node, pop_message);

        assert_eq!(result, Ok("$14\r\ndestornillador\r\n".to_string()));

    }

    #[test]
    fn test15_rpop_count_2_elements_returns_bulk_string(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, elements);
        
        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = list_comm.rpop(&mut node, pop_message);

        assert_eq!(result, Ok("*2\r\n$14\r\ndestornillador\r\n$8\r\nmartillo\r\n".to_string()));

    }

    #[test]
    fn test16_rpop_returns_nil_bulk_if_key_invalid(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();

        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = list_comm.lpop(&mut node, pop_message);

        assert_eq!(result, Ok("$-1\r\n".to_string()));
    }

    #[test]
    fn test17_lmove_pops_correctly_right(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let source_list: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let dest_list: Vec<String> = vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = list_comm.rpush(&mut node, source_list);
        let _ = list_comm.rpush(&mut node, dest_list);

        let move_message: Vec<String> = vec!["Herramientas".to_string(),"Items".to_string(), "RIGHT".to_string(), "LEFT".to_string()];
        let result_move = list_comm.lmove(&mut node, move_message);
        
        let mut list= VecDeque::new();
        let mut list_source_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_source_referencing = val;
            }
            Err(_) => (),
        }

        let mut result_source: VecDeque<String> = VecDeque::new();
        result_source.push_back("pala".to_string());
        result_source.push_back("martillo".to_string());

        assert_eq!(*list_source_referencing, result_source);
        assert_eq!(Ok("$14\r\ndestornillador\r\n".to_string()), result_move);

    }

    #[test]
    fn test18_lmove_pops_correctly_left(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let source_list: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let dest_list: Vec<String> = vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = list_comm.rpush(&mut node, source_list);
        let _ = list_comm.rpush(&mut node, dest_list);

        let move_message: Vec<String> = vec!["Herramientas".to_string(),"Items".to_string(), "LEFT".to_string(), "LEFT".to_string()];
        let result_move = list_comm.lmove(&mut node, move_message);
        
        let mut list= VecDeque::new();
        let mut list_source_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_source_referencing = val;
            }
            Err(_) => (),
        }

        let mut result_source: VecDeque<String> = VecDeque::new();
        result_source.push_back("martillo".to_string());
        result_source.push_back("destornillador".to_string());

        assert_eq!(*list_source_referencing, result_source);
        assert_eq!(Ok("$4\r\npala\r\n".to_string()), result_move);

    }

    #[test]
    fn test19_lmove_pushes_correctly_right(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let source_list: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let dest_list: Vec<String> = vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = list_comm.rpush(&mut node, source_list);
        let _ = list_comm.rpush(&mut node, dest_list);

        let move_message: Vec<String> = vec!["Herramientas".to_string(),"Items".to_string(), "LEFT".to_string(), "RIGHT".to_string()];
        let result_move = list_comm.lmove(&mut node, move_message);
        
        let mut list= VecDeque::new();
        let mut list_destination_referencing = &mut list;
        match node.get_element(&"Items".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_destination_referencing = val;
            }
            Err(_) => (),
        }

        let mut result_destination: VecDeque<String> = VecDeque::new();
        result_destination.push_back("espada".to_string());
        result_destination.push_back("hoz".to_string());
        result_destination.push_back("pala".to_string());


        assert_eq!(*list_destination_referencing, result_destination);
        assert_eq!(Ok("$4\r\npala\r\n".to_string()), result_move);

    }

    #[test]
    fn test20_lmove_pushes_correctly_left(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let source_list: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let dest_list: Vec<String> = vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = list_comm.rpush(&mut node, source_list);
        let _ = list_comm.rpush(&mut node, dest_list);

        let move_message: Vec<String> = vec!["Herramientas".to_string(),"Items".to_string(), "RIGHT".to_string(), "LEFT".to_string()];
        let result_move = list_comm.lmove(&mut node, move_message);
        
        let mut list= VecDeque::new();
        let mut list_destination_referencing = &mut list;
        match node.get_element(&"Items".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_destination_referencing = val;
            }
            Err(_) => (),
        }

        let mut result_destination: VecDeque<String> = VecDeque::new();
        result_destination.push_back("destornillador".to_string());
        result_destination.push_back("espada".to_string());
        result_destination.push_back("hoz".to_string());


        assert_eq!(*list_destination_referencing, result_destination);
        assert_eq!(Ok("$14\r\ndestornillador\r\n".to_string()), result_move);
    
    }
    #[test]
    fn test21_lmove_used_in_the_same_list(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let source_list: Vec<String> = vec!["Herramientas".to_string(),"pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        let _ = list_comm.rpush(&mut node, source_list);

        let move_message: Vec<String> = vec!["Herramientas".to_string(),"Herramientas".to_string(), "RIGHT".to_string(), "LEFT".to_string()];
        let result_move = list_comm.lmove(&mut node, move_message);
        
        let mut list= VecDeque::new();
        let mut list_destination_referencing = &mut list;
        match node.get_element(&"Herramientas".to_string()){
            Ok(value) => if let HashData::List(val) = value{
                list_destination_referencing = val;
            }
            Err(_) => (),
        }

        let mut result_destination: VecDeque<String> = VecDeque::new();
        result_destination.push_back("destornillador".to_string());
        result_destination.push_back("pala".to_string());
        result_destination.push_back("martillo".to_string());


        assert_eq!(*list_destination_referencing, result_destination);
        assert_eq!(Ok("$14\r\ndestornillador\r\n".to_string()), result_move);
    }

    #[test]
    fn test22_lmove_returns_nil_on_non_existing_source(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();

        let move_message: Vec<String> = vec!["Herramientas".to_string(),"Items".to_string(), "RIGHT".to_string(), "LEFT".to_string()];
        let result_move = list_comm.lmove(&mut node, move_message);
        
        
        assert_eq!(Ok("$-1\r\n".to_string()), result_move);
    }
}