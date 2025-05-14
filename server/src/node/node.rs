use std::collections::HashMap;

use super::hash_encoding::hash_encoding;
use writer::writer::*;
use hashdata::HashData;

#[derive(Debug, PartialEq)]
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

    /// Guarda en un archivo toda la informacion de los Hashlots
    pub fn save_to_file(&self) {
        match write_node_hashmap_to_file(&self.hashslots) {
            Ok(_) => {
                println!("Data saved to file successfully");
            },
            Err(_) => {
                println!("Error writing to file");
            }
        }
    }

    /// Carga desde un archivo la informacion de los Hashlots
    pub fn load_from_file(&mut self) {
        match read_from_file_to_node_hashmap() {
            Ok(data) => {
                self.hashslots = data;
            },
            Err(_) => {
                println!("Error reading from file");
            }
        }
    }
}

#[cfg(test)]
mod test{
    use crate::node::node::{HashData, Node};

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

    #[test]
    fn test06_leer_archivo(){
        let mut node1 = Node::new();
        let element = HashData::Text("Value".to_string());
        node1.update_slot("Key".to_string(), element);

        let mut node2 = Node::new();
        let element = HashData::Text("Value".to_string());
        node2.update_slot("Key".to_string(), element);

        node1.save_to_file();

        node1.load_from_file();
        
        assert_eq!(node1, node2);
    }
}