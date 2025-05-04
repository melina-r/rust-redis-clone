use std::collections::{HashMap, HashSet};

use super::encoding::hash_encoding;

pub enum HashData {
    Text(String),
    List(Vec<String>),
    Set(HashSet<String>)
}

impl HashData {
    pub fn to_text(&self) -> Option<&String> {
        match self {
            HashData::Text(content) => Some(content),
            _ => None,
        }
    }

    pub fn to_list(&self) -> Option<&Vec<String>> {
        match self {
            HashData::List(content) => Some(content),
            _ => None,
        }
    }

    pub fn to_set(&self) -> Option<&HashSet<String>> {
        match self {
            HashData::Set(content) => Some(content),
            _ => None,
        }
    }
}

pub struct Node {
    hashlslots: HashMap<u16, Vec<HashData>>,
}

impl Node {
    pub fn new() -> Node {
        let hashlslots: HashMap<u16, Vec<HashData>> = HashMap::new();
        Node { hashlslots }
    }

    /// Agrega un elemento a la lista dentro de ese slot y si no existe lo crea
    pub fn update_slot(&mut self, key: u16, value: HashData) {
        if self.hashlslots.contains_key(&key) {
            if let Some(vec) = self.hashlslots.get_mut(&key) {
                vec.push(value);
            }
        } else {
            self.hashlslots.insert(key, vec![value]);
        }
    }
    

    pub fn get_element(&self, key: u16) -> Option<&Vec<HashData>> {
        self.hashlslots.get(&key)
    }

    pub fn get_key(&self, key: String) -> u16 {
        hash_encoding::hash_slot(&key)
    }
}
