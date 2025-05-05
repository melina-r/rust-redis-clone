use core::hash;
use std::collections::{HashMap, HashSet, VecDeque};

use super::hash_encoding::hash_encoding;


#[derive(Debug, PartialEq)]
pub enum HashData {
    Text(String),
    List(VecDeque<String>),
    Set(HashSet<String>)
}

type Slot = HashMap<String, HashData>;
pub struct Node {
    hashslots: HashMap<u16, Slot>,
}

impl Node {
    pub fn new() -> Node {
        let hashslots: HashMap<u16, Slot> = HashMap::new();
        Node { hashslots }
    }

    /// Agrega un elemento al HashMap dentro de ese slot y si no existe lo crea
    pub fn update_slot(&mut self, key: String, value: HashData) {
        let key_slot = hash_encoding::hash_slot(&key);
        if let Some(hashmap) = self.hashslots.get_mut(&key_slot) {
            hashmap.insert(key,value);
            
        } else {
            let mut new_hashmap: HashMap<String,HashData> = HashMap::new();
            new_hashmap.insert(key, value);
            self.hashslots.insert(key_slot, new_hashmap);
        }   
    }

    pub fn get_element(&mut self, key: &String) -> Result<&mut HashData, ()> {
        match self.hashslots.get_mut(&self.get_key(key)){
            Some(value) => match value.get_mut(key){
                                                        Some(element) => Ok(element),
                                                        None => Err(()),
                                                        },
            None => Err(()),
            
        }
    }

    pub fn get_key(&self, key: &String) -> u16 {
        hash_encoding::hash_slot(key)
    }
}
