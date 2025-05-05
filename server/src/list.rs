use std::collections::VecDeque;

use crate::node::node::{Node, HashData};
pub struct ListCommands{}

impl ListCommands{
    pub fn new() -> ListCommands{
        ListCommands{}
    }

    pub fn lpush(&self, node: &mut Node, key: String, elements: Vec<String>) -> Result<(),(),>{
        let mut new_list: VecDeque<String> = VecDeque::new();
        let mut list= &mut new_list;
        let mut exists = true;
        match node.get_element(&key){
            Ok(value) => match value{
                                            HashData::List(list_val) => list = list_val,
                                            HashData::Set(_) => return Err(()),
                                            HashData::Text(_) => return Err(()),
                                        },
            Err(_) => exists = false,                       
        }
        for element in elements{
            list.push_back(element);
        }
        if !exists{
            node.update_slot(key, HashData::List(new_list));
        }
        Ok(())   
    }

    pub fn rpush(&self, node: &mut Node, key: String, elements: Vec<String>) -> Result<(),(),>{
        let mut new_list: VecDeque<String> = VecDeque::new();
        let mut list= &mut new_list;
        let mut exists = true;
        match node.get_element(&key){
            Ok(value) => match value{
                                            HashData::List(list_val) => list = list_val,
                                            HashData::Set(_) => return Err(()),
                                            HashData::Text(_) => return Err(()),
                                        },
            Err(_) => exists = false,                       
        }
        for element in elements{
            list.push_front(element);
        }
        if !exists{
            node.update_slot(key, HashData::List(new_list));
        }
        Ok(())   
    }

}

#[cfg(test)]
mod test{
    use std::collections::VecDeque;
    use crate::node::node::{Node, HashData};
    use super::ListCommands;

    
    #[test]
    fn test01_lpush_creates_new_list_and_push(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let key = String::from("Herramientas");
        let elements: Vec<String> = vec!["pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        
        assert_eq!(Err(()), node.get_element(&key));

        let _ = list_comm.lpush(&mut node, key, elements);
        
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
    fn test02_lpush_used_twice_times(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
    
        let _ = list_comm.lpush(&mut node, String::from("Herramientas"), elements);
        
        let more_elements: Vec<String> = vec!["pinza".to_string(), "llave_inglesa".to_string()];
        let _ = list_comm.lpush(&mut node, String::from("Herramientas"), more_elements);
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
    fn test03_rpush_creates_new_list_and_push(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let key = String::from("Herramientas");
        let elements: Vec<String> = vec!["pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
        
        assert_eq!(Err(()), node.get_element(&key));

        let _ = list_comm.rpush(&mut node, key, elements);
        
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
    fn test04_rpush_used_twice_times(){
        let list_comm = ListCommands::new();
        let mut node = Node::new();
        let elements: Vec<String> = vec!["pala".to_string(), "martillo".to_string(), "destornillador".to_string()];
    
        let _ = list_comm.rpush(&mut node, String::from("Herramientas"), elements);
        
        let more_elements: Vec<String> = vec!["pinza".to_string(), "llave_inglesa".to_string()];
        let _ = list_comm.rpush(&mut node, String::from("Herramientas"), more_elements);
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
}