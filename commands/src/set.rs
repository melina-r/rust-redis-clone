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
    use std::collections::HashSet;

    use server::node::node::{HashData, Node};

    /// args: [key, member, [members...]]
    pub fn sadd(node: &mut Node, args: Vec<String>) -> Result<(), ()>{
        let mut new_set = HashSet::new();
        let mut set = &mut new_set; 
        let mut exists = true;
        let key = args[0].to_string();
        println!("vamos a obtener el set...");
        match node.get_element(&key){
            Ok(value) => match value{
                                            HashData::Set(set_val) => set = set_val,
                                            HashData::List(_) => return Err(()),
                                            HashData::Text(_) => return Err(()),
                                        },
            Err(_) => exists = false,                       
        }
        
        let elements = args.iter().next();
        println!("vamos a agregar elementos...");
        while let Some(elem) = elements {
            set.insert(elem.to_string());
        }

        if !exists {
            node.update_slot(key, HashData::Set(new_set));
        }

        Ok(())
    }
}


#[cfg(test)]
mod test {
    use std::collections::HashSet;

    use server::node::node::{HashData, Node};

    use super::set::sadd;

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
}