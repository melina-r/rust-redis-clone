/*
Comandos Sets:
SADD            key         member          [member ...]
SCARD           key
SDIFF           key         [key ...]
SINTER          key         [key ...]
SINTERCARD      numkeys     key             [key ...]       [LIMIT limit]
SISMEMBER       key         member
SMEMBERS        key
SMOVE           source      destination     member
SPOP            key         [count]
SREM            key         member          [member ...]
SSCAN           key         cursor          [MATCH pattern] [COUNT count]
SUNION          key         [key ...]
*/

mod set {
    use std::collections::{HashSet, VecDeque};

    use crate::{commands::errors::CommandError, node::node::{HashData, Node}};
    
    
     //It searchs in the node for a key value, and if key exists and it's value has type HashData::List it returns the value inside
    //HashData::List wrapped in a Result.
    fn search_in_slot<'a>(node: &'a mut Node, key: &String) -> Result<&'a mut HashSet<String>, CommandError>{
        match node.get_element(key){
            Ok(value) => match value{
                                            HashData::Set(set_val) => return Ok(set_val),
                                            HashData::List(_) => return Err(CommandError::InvalidType),
                                            HashData::Text(_) => return Err(CommandError::InvalidType),
                                        },
            Err(_) => Err(CommandError::NoValueAssociated),                       
        }
    }

    fn search_in_slot_non_mutable<'a>(node: &'a Node, key: &String) -> Result<&'a HashSet<String>, CommandError>{
        match node.get_element_non_mut(key){
            Ok(value) => match value{
                                            HashData::Set(set_val) => return Ok(set_val),
                                            HashData::List(_) => return Err(CommandError::InvalidType),
                                            HashData::Text(_) => return Err(CommandError::InvalidType),
                                        },
            Err(_) => Err(CommandError::NoValueAssociated),                       
        }
    }

    /// args: [key, member, [members...]]
    pub fn sadd(node: &mut Node, mut args: Vec<String>) -> Result<(), ()>{
        let mut new_set = HashSet::new();
        let mut set = &mut new_set; 
        let mut exists = true;
        let key = args.remove(0);
        println!("vamos a obtener el set...");
        match node.get_element(&key){
            Ok(value) => match value{
                                            HashData::Set(set_val) => set = set_val,
                                            HashData::List(_) => return Err(()),
                                            HashData::Text(_) => return Err(()),
                                        },
            Err(_) => exists = false,                       
        }

        println!("vamos a agregar elementos...");
        while !args.is_empty() {
            set.insert(args.remove(0));
        }

        if !exists {
            node.update_slot(key, HashData::Set(new_set));
        }
        Ok(())
    }

    pub fn sinter(node: &mut Node, mut args: Vec<String>) -> Result<String, CommandError>{
        if args.len() < 2{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = search_in_slot_non_mutable(node, &args[0])?;
        let mut interseccion: VecDeque<&String> = set1.iter().collect();
        

        let mut iterator: usize = 1;
        while iterator < args.len(){
            let another_set = search_in_slot_non_mutable(node, &args[iterator])?;
            let mut vec_iter = 0;
            while vec_iter < interseccion.len(){
                if !another_set.contains(interseccion[vec_iter]){
                    interseccion.remove(vec_iter);
                }
                else{
                    vec_iter += 1;
                }
            }
            iterator += 1;
        }
        Ok(parse_array_resp(interseccion))
        
    }

    fn parse_to_bulk_string_resp(value: &String) -> String{
        let size = value.len();
        
        let mut value_as_bulk = String::from('$');
        value_as_bulk.push_str(size.to_string().as_str());
        value_as_bulk.push_str("\r\n");
        value_as_bulk.push_str(value.as_str());
        value_as_bulk.push_str("\r\n");

        value_as_bulk
    }

    /*fn parse_usize_resp(&self, value: usize) -> String{
        let mut result = String::from(':');
        result.push_str(value.to_string().as_str());
        result.push_str("\r\n");
        result
    }*/

    fn parse_array_resp(mut values: VecDeque<&String>) -> String{
        let size = values.len();
        let mut result = String::from('*');
        result.push_str(size.to_string().as_str());
        result.push_str("\r\n");
        for _n in 0..size{
            if let Some(val) = values.pop_front(){
                result.push_str(parse_to_bulk_string_resp(&val).as_str())
            }else{
                result.push_str("$-1\r\n")
            }
        }
        result
    }
}


#[cfg(test)]
mod test {
    use std::collections::{HashSet, VecDeque};

    use crate::{commands::errors::CommandError, node::node::{HashData, Node}};

    use super::set::*;


    #[test]
    fn test_add_elements_inexistent_key() {
        let mut node = Node::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string()
        ];
        
        println!("llamamos sadd...");
        let _= sadd(&mut node, elements);
        let mut expected_set = HashSet::new();
        expected_set.insert("pala".to_string());
        expected_set.insert("martillo".to_string());

        assert_eq!(
            node.get_element(&"herramientas".to_string()), 
            Ok(&mut HashData::Set(expected_set))
        );
    }

    #[test]
    fn test04_sinter_with_two_sets() -> Result<(), CommandError>{
        let mut node = Node::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(), 
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _= sadd(&mut node, elements_1);
        let _= sadd(&mut node, elements_2);

        let args: Vec<String> = vec!["herramientas_1".to_string(), "herramientas_2".to_string()];
        let result = sinter(&mut node, args)?;

        assert!(result.contains("*2\r\n"));
        assert!(result.contains("$8\r\nmartillo\r\n"));
        assert!(result.contains("$11\r\nllave_allen\r\n"));

        Ok(())
    }


    #[test]
    fn test05_sinter_with_three_sets() -> Result<(), CommandError>{
        let mut node = Node::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(), 
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let elements_3: Vec<String> = vec![
            "herramientas_3".to_string(), //key
            "llave_inglesa".to_string(), 
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _= sadd(&mut node, elements_1);
        let _= sadd(&mut node, elements_2);
        let _= sadd(&mut node, elements_3);

        let args: Vec<String> = vec!["herramientas_1".to_string(), "herramientas_2".to_string(), "herramientas_3".to_string()];
        let result = sinter(&mut node, args)?;

        assert!(result.contains("*1\r\n"));
        assert!(result.contains("$11\r\nllave_allen\r\n"));

        Ok(())
    }

    #[test]
    fn test06_sinter_with_not_matching_values() -> Result<(), CommandError>{
        let mut node = Node::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(), 
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let elements_3: Vec<String> = vec![
            "herramientas_3".to_string(), //key
            "llave_inglesa".to_string(), 
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _= sadd(&mut node, elements_1);
        let _= sadd(&mut node, elements_2);
        let _= sadd(&mut node, elements_3);

        let args: Vec<String> = vec!["herramientas_1".to_string(), "herramientas_2".to_string(), "herramientas_3".to_string()];
        let result = sinter(&mut node, args);

        assert_eq!(result, Ok("*0\r\n".to_string()));

        Ok(())
    }

}