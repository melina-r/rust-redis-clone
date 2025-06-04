use super::hash_encoding::redis_hash_encoding;
use hashdata::HashData;
use std::{collections::HashMap, net::Ipv4Addr};
use writer::writer::*;
use uuid::Uuid;
use std::net::{TcpListener, TcpStream};

// #[derive(Debug, PartialEq)]
pub struct Node {
    hashslots: HashMap<String, HashData>,
    id: u32,
    port: u16,
    ip: Ipv4Addr,
    master_id: Option<u32>,
    master_port: Option<u16>,
    last_ping: String,
    last_pong: String,
    config_epoch: String,
    link_state: bool,
    known_nodes: Vec<NeighborNode>, 
    assigned_haslots: (u16, u16)
}   

pub struct NeighborNode{
    socket: TcpStream,
    assigned_haslots: (u16, u16)
}

impl NeighborNode {
    pub fn new(socket: TcpStream, assigned_haslots: (u16, u16)) -> NeighborNode {
        NeighborNode { socket, assigned_haslots }
    }
}

// impl Default for Node {
//     fn default() -> Self {
//         Self::new(0, 0, 0, 16383)
//     }
// }

#[allow(dead_code)]
impl Node {

    pub fn new(port: u16, ip: Ipv4Addr ,starting_hashlot: u16, finishing_hashlot: u16) -> Option<Node> {
        let hashslots: HashMap<String, HashData> = HashMap::new();
        let mut node = Node { hashslots,
            id: Uuid::new_v4().as_u128() as u32,
            port: port,
            ip: ip,
            master_id: None,
            master_port: None,
            last_ping: String::new(),
            last_pong: String::new(),
            config_epoch: String::new(),
            link_state: false, 
            known_nodes: Vec::new(),
            assigned_haslots: (starting_hashlot, finishing_hashlot),
        };
        Self::connect_nodes(&mut node, ip, port).unwrap();
        Some(node)
    }

    pub fn connect_nodes(node: &mut Node, ip: Ipv4Addr, port: u16) -> Result<TcpListener, String> {
        let listener =  match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(e) => return Err(format!("Failed to connect to {}:{}. Error: {}", ip, port, e)),
        };

        for stream in listener.incoming() {
            match stream {
                Ok(val) => {
                    let neighbor_node = NeighborNode::new(val, (0, 0)); // Asignar un rango de hashslots por defecto
                    node.add_neighbor(neighbor_node);
                }
                Err(e) => return Err(format!("Failed to connect to {}:{}. Error: {}", ip, port, e)),
            }
        }
        Ok(listener)

    }

    pub fn get_id(&self) -> u32 {
        self.id
    }

    /// Agrega en el hashMap 'HashSlots' una nueva clave del tipo String, con un nuevo valor del tipo HashData
    /// Puede ser un String, un Set o una Lista
    pub fn update_slot(&mut self, key: String, value: HashData) {
        self.hashslots.insert(key, value);
    }

    /// Obtener de HashSlots un valor basado en una clave del tipo String
    pub fn get_element(&mut self, key: &String) -> Option<&mut HashData> {
        self.hashslots.get_mut(key)
    }

    /// Remueve un elemento del HashSlots basado en una clave del tipo String
    pub fn get_element_non_mut(&self, key: &String) -> Option<&HashData> {
        self.hashslots.get(key)
    }

    pub fn remove_element(&mut self, key: &String) -> Option<HashData> {
        self.hashslots.remove(key)
    }

    /// Transforma en valor de una clave del tipo String a un valor codificado del tipo u16
    pub fn get_key(&self, key: &str) -> u16 {
        redis_hash_encoding::hash_slot(key)
    }

    /// Devuelve el tamaño del HashSlots en usize
    pub fn hashlots_size(&self) -> usize {
        self.hashslots.len()
    }

    /// Guarda en un archivo toda la informacion de los Hashlots
    pub fn save_to_file(&self) {
        match write_node_hashmap_to_file(&self.hashslots) {
            Ok(_) => {
                // println!("Data saved to file successfully");
            }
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
            }
            Err(_) => {
                println!("Error reading from file");
            }
        }
    }

    /// Agrega un Nodo conocido al listado de Nodos Vecinos
    pub fn add_neighbor(&mut self, neighbor: NeighborNode) {
        self.known_nodes.push(neighbor);
    }
}

// #[ignore]
// #[cfg(test)]
// mod test {
//     use crate::node::redis_node::{HashData, Node};

//     #[test]
//     fn test01_agregar_valor_al_hashmap() {
//         let mut node = Node::new();
//         let element = HashData::Text("Value".to_string());
//         node.update_slot("Key".to_string(), element);

//         assert!(node.hashlots_size() == 1);
//     }

//     #[test]
//     fn test02_remover_valor_del_hashmap() {
//         let mut node = Node::new();
//         let element = HashData::Text("Value".to_string());

//         node.update_slot("Key".to_string(), element);
//         node.remove_element(&"key".to_string());

//         assert_eq!(
//             node.remove_element(&"Key".to_string()).unwrap(),
//             HashData::Text("Value".to_string())
//         );
//         assert!(node.hashlots_size() == 0);
//     }

//     #[test]
//     fn test03_obtener_valor_del_hashmap() {
//         let mut node = Node::new();
//         let element = HashData::Text("Value".to_string());
//         node.update_slot("Key".to_string(), element);

//         assert_eq!(
//             node.get_element(&"Key".to_string()).unwrap(),
//             &HashData::Text("Value".to_string())
//         );
//     }

//     #[test]
//     fn test04_obtener_valor_no_existente_del_hashmap() {
//         let mut node = Node::new();
//         let element = HashData::Text("Value".to_string());
//         node.update_slot("Key".to_string(), element);

//         assert!(node.get_element(&"Key2".to_string()).is_none());
//     }

//     #[test]
//     fn test05_getkey() {
//         let node = Node::new();

//         assert_eq!(node.get_key("Key"), 13885);
//     }

//     #[test]
//     fn test06_leer_archivo() {
//         let mut node1 = Node::new();
//         let element = HashData::Text("Value".to_string());
//         node1.update_slot("Key".to_string(), element);

//         let mut node2 = Node::new();
//         let element = HashData::Text("Value".to_string());
//         node2.update_slot("Key".to_string(), element);

//         node1.save_to_file();

//         node1.load_from_file();

//         assert_eq!(node1, node2);
//     }
// }
