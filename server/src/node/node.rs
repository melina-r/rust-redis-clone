use std::collections::{HashMap, HashSet, LinkedList};

use super::hash_encoding::hash_encoding;

pub enum HashData {
    Text(String),
    List(Vec<String>),
    Set(HashSet<String>)
}

pub struct Node {
    hashlslots: HashMap<u16, LinkedList<HashData>>,
}

impl Node {
    pub fn new() -> Node {
        let hashlslots: HashMap<u16, LinkedList<HashData>> = HashMap::new();
        Node { hashlslots }
    }

    /// Agrega un elemento a la lista dentro de ese slot y si no existe lo crea
    pub fn update_slot(&mut self, key: u16, value: HashData) {
        if let Some(list) = self.hashlslots.get_mut(&key) {
            list.push_back(value);
            
        } else {
            let mut new_list: LinkedList<HashData> = LinkedList::new();
            new_list.push_back(value);
            self.hashlslots.insert(key, new_list);
        }   
    }

    pub fn get_element(&self, key: u16) -> Result<&LinkedList<HashData>, ()> {
        match self.hashlslots.get(&key){
            Some(value) => Ok(value),
            None => Err(()),
            
        }
    }

    pub fn get_key(&self, key: String) -> u16 {
        hash_encoding::hash_slot(&key)
    }
}
