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

    use protocol::serializer::Serializer;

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

    //Add the specified members to the set stored at key. Specified members that are already a member of this set are ignored. 
    //If key does not exist, a new set is created before adding the specified members.

    //An error is returned when the value stored at key is not a set.
    pub fn sadd(node: &mut Node, mut args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        let mut new_set = HashSet::new();
        let mut set = &mut new_set; 
        let mut exists = true;
        let key = args.remove(0);
        match node.get_element(&key){
            Ok(value) => match value{
                                            HashData::Set(set_val) => set = set_val,
                                            HashData::List(_) => return Err(CommandError::InvalidType),
                                            HashData::Text(_) => return Err(CommandError::InvalidType),
                                        },
            Err(_) => exists = false,                       
        }

        let elements_len = args.len();

        while !args.is_empty() {
            set.insert(args.remove(0));
        }

        if !exists {
            node.update_slot(key, HashData::Set(new_set));
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_integer_from_usize(&elements_len))
    }

    //Returns the members of the set resulting from the intersection of all the given sets.
    //Keys that do not exist are considered to be empty sets.
    pub fn sinter(node: &mut Node, args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        if args.len() == 0{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = match search_in_slot_non_mutable(node, &args[0]){
            Ok(value) => value,
            Err(_) => &HashSet::new(),
        };
        let mut intersection: Vec<&String> = set1.iter().collect();
        

        let mut iterator: usize = 1;
        while iterator < args.len() && !intersection.is_empty(){
            let another_set = match search_in_slot_non_mutable(node, &args[iterator]){
                Ok(value) => value,
                Err(_) => &HashSet::new(),
            };            
            let mut vec_iter = 0;
            while vec_iter < intersection.len(){
                if !another_set.contains(intersection[vec_iter]){
                    intersection.remove(vec_iter);
                }
                else{
                    vec_iter += 1;
                }
            }
            iterator += 1;
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_bulk_strings_array_with_references(&intersection))
    }

    //Returns all the members of the set value stored at key.
    pub fn smember(node: &Node, args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        if args.len() != 1{
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = search_in_slot_non_mutable(node, &args[0])?;
        let members: Vec<&String> = set1.iter().collect();

        let serializer = Serializer::new();
        Ok(serializer.serialize_bulk_strings_array_with_references(&members))
    }

    pub fn scard(node: &Node, args: Vec<String>) -> Result< Vec<u8> , CommandError >{
        if args.len() != 1{
            return Err(CommandError::InvalidArrayStringSize);
        }
        
        let serializer = Serializer::new();

        match search_in_slot_non_mutable(node, &args[0]){
            Ok(val) => return Ok(serializer.serialize_integer_from_usize(&val.len())),
            Err(_) => return Ok(serializer.serialize_integer_from_usize(&0)),
        };
    }
}


#[cfg(test)]
mod test {
    use std::collections::{HashSet, VecDeque};

    use crate::{commands::errors::CommandError, node::node::{HashData, Node}};

    use super::set::*;


    #[test]
    fn test01_add_elements_inexistent_key() -> Result< (), CommandError >{
        let mut node = Node::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string()
        ];
        let result = sadd(&mut node, elements)?;
        let mut expected_set = HashSet::new();
        expected_set.insert("pala".to_string());
        expected_set.insert("martillo".to_string());
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":2\r\n", result);
        assert_eq!(
            node.get_element(&"herramientas".to_string()), 
            Ok(&mut HashData::Set(expected_set))
        );

    Ok(())        
    }

    #[test]
    fn test02_add_elements_existent_key() -> Result< (), CommandError >{
        let mut node = Node::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string()
        ];
        let _ = sadd(&mut node, elements)?;

         let elements_2: Vec<String> = vec![
            "herramientas".to_string(), //key
            "llave_allen".to_string(), 
        ];

        let mut expected_set = HashSet::new();
        expected_set.insert("pala".to_string());
        expected_set.insert("martillo".to_string());
        expected_set.insert("llave_allen".to_string());

        let result = sadd(&mut node, elements_2)?;

        let result = String::from_utf8_lossy(&result);

        assert_eq!(":1\r\n", result);
        assert_eq!(
            node.get_element(&"herramientas".to_string()), 
            Ok(&mut HashData::Set(expected_set))
        );

    Ok(())        
    }

    #[test]
    fn test03_sinter_with_one_sets() -> Result<(), CommandError>{
        let mut node = Node::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let _= sadd(&mut node, elements_1);

        let args: Vec<String> = vec!["herramientas_1".to_string()];
        let result = sinter(&mut node, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*4\r\n"));
        assert!(result_as_string.contains("$8\r\nmartillo\r\n"));
        assert!(result_as_string.contains("$11\r\nllave_allen\r\n"));
        assert!(result_as_string.contains("$4\r\npala\r\n"));
        assert!(result_as_string.contains("$5\r\npinza\r\n"));


        Ok(())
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

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*2\r\n"));
        assert!(result_as_string.contains("$8\r\nmartillo\r\n"));
        assert!(result_as_string.contains("$11\r\nllave_allen\r\n"));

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
        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*1\r\n"));
        assert!(result_as_string.contains("$11\r\nllave_allen\r\n"));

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
        let result = sinter(&mut node, args)?;

        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_as_string, "*0\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test07_sinter_with_an_inexistent_key() -> Result<(), CommandError>{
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

        let args: Vec<String> = vec!["herramientas_1".to_string(), "herramientas_2".to_string(), "herramientas_3".to_string()];
        let result = sinter(&mut node, args)?;

        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_as_string, "*0\r\n".to_string());

        Ok(())
    }


    #[test]
    fn test08_smembers() -> Result< () , CommandError >{
        let mut node = Node::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(), 
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _= sadd(&mut node, elements_1);

        let args: Vec<String> = vec!["books".to_string()];
        let result = smember(&mut node, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*4\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(result_as_string.contains("$7\r\nRayuela\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test09_scard_with_existent_key() -> Result< (), CommandError >{
        let mut node = Node::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(), 
            "martillo".to_string(),
            "llave_allen".to_string(),
            "pinza".to_string(),
        ];
        let _ = sadd(&mut node, elements)?;

        let result = scard(&node, vec!["herramientas".to_string()])?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":4\r\n", result);

        Ok(())        
    }

    #[test]
    fn test09_scard_with_inexistent_key() -> Result< (), CommandError >{
        let node = Node::new();
    
        let result = scard(&node, vec!["herramientas".to_string()])?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":0\r\n", result);

        Ok(())        
    }
}