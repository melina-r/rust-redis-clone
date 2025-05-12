use std::collections::{HashMap, HashSet, VecDeque};

use super::hash_encoding::hash_encoding;


#[derive(Debug, PartialEq)]
pub enum HashData {
    Text(String),
    List(VecDeque<String>),
    Set(HashSet<String>)
}

pub struct Node {
    hashslots: HashMap<String, HashData>,
}

impl Node {
    pub fn new() -> Node {
        let hashslots: HashMap<String, HashData> = HashMap::new();
        Node { hashslots }
    }

    /// Agrega en el hashMap 'HashSlots' una nueva clave del tipo String, con un nuevo valor del tipo HashData
    /// Puede ser un String, un Set o una Lista
    pub fn update_slot(&mut self, key: String, value: HashData) {
        self.hashslots.insert(key,value); 
    }

    /// Obtener de HashSlots un valor basado en una clave del tipo String
    pub fn get_element(&mut self, key: &String) -> Result<&mut HashData, ()> {
        match self.hashslots.get_mut(key){
            Some(value) => Ok(value),
            None => Err(()),
        }
    }

    // Remueve un elemento del HashSlots basado en una clave del tipo String
    pub fn get_element_non_mut(&self, key: &String) -> Result<&HashData, ()> {
        match self.hashslots.get(key){
            Some(value) => Ok(value),
            None => Err(()),
        }
    }

    pub fn remove_element(&mut self, key: &String) -> Option<HashData>{
        self.hashslots.remove(key)
    }

    /// Transforma en valor de una clave del tipo String a un valor codificado del tipo u16
    pub fn get_key(&self, key: &String) -> u16 {
        hash_encoding::hash_slot(key)
    }

    /// Devuelve el tamaño del HashSlots en usize
    pub fn hashlots_size(&self) -> usize {
        self.hashslots.len()
    }
}

#[cfg(test)]
mod test{
    use crate::node::node::{HashData, Node};
    // use std::collections::{HashMap, HashSet, VecDeque};
    // use super::hash_encoding::hash_encoding;

    #[test]
    fn test01_agregar_valor_al_hashmap(){
        let mut node = Node::new();
        let element = HashData::Text("Value".to_string());
        node.update_slot("Key".to_string(), element);
        
        assert!(node.hashlots_size() == 1);
    }

    #[test]
    fn test02_remover_valor_del_hashmap(){
        let mut node = Node::new();
        let element = HashData::Text("Value".to_string());
        
        node.update_slot("Key".to_string(), element);
        node.remove_element(&"key".to_string());
        
        assert_eq!(node.remove_element(&"Key".to_string()).unwrap(), HashData::Text("Value".to_string()));
        assert!(node.hashlots_size() == 0);
    }

    #[test]
    fn test03_obtener_valor_del_hashmap(){
        let mut node = Node::new();
        let element = HashData::Text("Value".to_string());
        node.update_slot("Key".to_string(), element);
        
        assert_eq!(node.get_element(&"Key".to_string()).unwrap(), &HashData::Text("Value".to_string()));
    }

    #[test]
    fn test04_obtener_valor_no_existente_del_hashmap(){
        let mut node = Node::new();
        let element = HashData::Text("Value".to_string());
        node.update_slot("Key".to_string(), element);
        
        assert_eq!(node.get_element(&"Key2".to_string()).is_err(), true);
    }

    #[test]
    fn test05_getkey(){
        let node = Node::new();

        assert_eq!(node.get_key(&"Key".to_string()), 13885);
    }
}