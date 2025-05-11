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

    /// Agrega en HashSlots una nueva clave con un nuveo HashData
    pub fn update_slot(&mut self, key: String, value: HashData) {
        self.hashslots.insert(key,value); 
    }

    pub fn get_element(&mut self, key: &String) -> Result<&mut HashData, ()> {
        match self.hashslots.get_mut(key){
            Some(value) => Ok(value),
            None => Err(()),
        }
    }

    pub fn get_element_non_mut(&self, key: &String) -> Result<&HashData, ()> {
        match self.hashslots.get(key){
            Some(value) => Ok(value),
            None => Err(()),
        }
    }

    pub fn remove_element(&mut self, key: &String) -> Option<HashData>{
        self.hashslots.remove(key)
    }

    pub fn get_key(&self, key: &String) -> u16 {
        hash_encoding::hash_slot(key)
    }
}
