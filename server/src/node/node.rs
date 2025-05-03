use std::collections::{HashMap, HashSet};

const SLOTS_CANT: usize = 16384; 

enum HashData {
    Text(String),
    List(Vec<String>),
    Set(HashSet<String>)
}

pub struct Node {
    hashlslots: HashMap<u16, List<HashData>>,
}

impl Node {
    pub fn new() -> Node {
        let hashlslots: HashMap<u16, List<HashData>> = HashMap::new();
        Node { hashlslots }
    }

    /// Agrega un elemento a la lista dentro de ese slot y si no existe lo crea
    pub fn update_slot(&self, key: u16, value: HashData) {
        if self.hashlslots.contains_key(key) {
            self.hashlslots.get(key).insert(value)
        } else {
            self.hashlslots.insert(key, List::from(value))
        }   
    }

    pub fn get_element(&self, key: u16) -> HashData {
        self.hashlslots.get(key)
    }

    pub fn get_key(&self, key: String) -> u16 {
        hash_encoding::hash_slot(key)
    }
}
