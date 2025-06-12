use crate::commands::{errors::CommandError, list_commands::list::*, set_commands::set::*, string_commands::string::*};

use super::hash_encoding::redis_hash_encoding;
use hashdata::HashData;
use std::{collections::{HashMap, HashSet, VecDeque}, net::Ipv4Addr, ptr::hash, sync::{mpsc::Sender, Arc, Mutex}, thread};
use writer::writer::*;
use uuid::Uuid;
use std::net::{TcpListener, TcpStream};

type KnownNodesReference = Arc<Mutex<Vec<NeighborNode>>>;

const COMMANDS: &str = "lpush rpush lpop rpop lmove lset lindex linsert ltrim llen lrem lrange
                            sadd scard sismember smembers sunion sinter sdiff smove spop srem 
                            append get getdel getrange getset set strlen mget mset incr decr";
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
    known_nodes: KnownNodesReference, 
    assigned_haslots: (u16, u16),
    logger: Sender<Vec<u8>>
}   

pub struct NeighborNode{
    socket: TcpStream,
    assigned_haslots: (u16, u16)
}

impl NeighborNode {
    pub fn new(socket: TcpStream, assigned_haslots: (u16, u16)) -> NeighborNode {
        NeighborNode { socket, assigned_haslots }
    }

    pub fn get_addr(&self) -> String {
        match self.socket.peer_addr() {
            Ok(addr) => format!("{}:{}", addr.ip(), addr.port()),
            Err(_) => String::new()
        }
    }
}

// impl Default for Node {
//     fn default() -> Self {
//         Self::new(0, 0, 0, 16383)
//     }
// }

#[allow(dead_code)]
impl<'a> Node {

    pub fn new(port: u16, ip: Ipv4Addr ,starting_hashlot: u16, finishing_hashlot: u16, logger: Sender<Vec<u8>>) -> Option<Node> {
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
            known_nodes: Arc::new(Mutex::new(Vec::new())),
            assigned_haslots: (starting_hashlot, finishing_hashlot),
            logger
        };
        Self::connect_nodes(&mut node, ip, port);
        Some(node)
    }

    fn get_logger(&mut self) -> &Sender<Vec<u8>> {
        &self.logger
    }

    fn log_message(logger: &Sender<Vec<u8>>, message: &str) {
        if let Err(err) = logger.send(message.as_bytes().to_vec()) {
            println!("ERROR ENVIANDO AL LOG: {}", err); // TODO: manejar el error del logger
        };
    }

    pub fn get_neighbors_reference(&mut self) -> KnownNodesReference {
        self.known_nodes.clone()
    }

    pub fn connect_nodes(node: &mut Node, ip: Ipv4Addr, port: u16) {
        let logger = node.get_logger().clone();
        let listener =  match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(err) => {
                let log = format!("[ERR] Error al abrir el stream de escucha para las conexiones al nodo: {}", err);
                Node::log_message(&logger, &log);
                return
            },
        };

        let neighbors = node.get_neighbors_reference();
        thread::spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(val) => {
                        let neighbor_node = NeighborNode::new(val, (0, 0)); // Asignar un rango de hashslots por defecto
                        match neighbors.lock() {
                            Ok(mut vec) => vec.push(neighbor_node),
                            Err(_) => break
                        }
                    }
                    Err(err) => {
                        let log = format!("[ERR] Error al aceptar conexión al nodo: {}", err);
                        Node::log_message(&logger, &log);
                        break
                    },
                }
            }
        });
    }

    pub fn get_id(&self) -> u32 {
        self.id
    }

    /// Agrega en el hashMap 'HashSlots' una nueva clave del tipo String, con un nuevo valor del tipo HashData
    /// Puede ser un String, un Set o una Lista
    pub fn update_slot(&mut self, key: String, value: HashData) {
        self.hashslots.insert(key, value);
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
        if let Ok(mut vec) = self.known_nodes.lock() {
            vec.push(neighbor)
        }
    }

    pub fn execute_command(&mut self, command: String, mut args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        if args.is_empty(){
            return Err(CommandError::InvalidArrayStringValue)
        }
        match command.as_str() {
                "lpush" => {
                    Self::is_in_hashlot(&args[0])?;
                    lpush(&mut self.hashslots, args)
                }
                "rpush" => {
                    Self::is_in_hashlot(&args[0])?;
                    rpush(&mut self.hashslots, args)
                }
                "lpop" => {
                    Self::is_in_hashlot(&args[0])?;
                    lpop(&mut self.hashslots, args)
                }
                "rpop" => {
                    Self::is_in_hashlot(&args[0])?;
                    rpop(&mut self.hashslots, args)
                }
                "lmove" => {
                    Self::is_in_hashlot(&args[0])?;
                    Self::is_in_hashlot(&args[1])?;
                    lmove(&mut self.hashslots, args)
                }
                "lset" => {
                    Self::is_in_hashlot(&args[0])?;
                    lset(&mut self.hashslots, args)
                }
                "lindex" => {
                    Self::is_in_hashlot(&args[0])?;
                    lindex(&mut self.hashslots, args)
                }
                "linsert" => {
                    Self::is_in_hashlot(&args[0])?;
                    linsert(&mut self.hashslots, args)
                }
                "ltrim" => {
                    Self::is_in_hashlot(&args[0])?;
                    ltrim(&mut self.hashslots, args)
                }
                "llen" => {
                    Self::is_in_hashlot(&args[0])?;
                    llen(&mut self.hashslots, args)
                }
                "lrem" => {
                    Self::is_in_hashlot(&args[0])?;
                    lrem(&mut self.hashslots, args)
                }
                "lrange" => {
                    Self::is_in_hashlot(&args[0])?;
                    lrange(&mut self.hashslots, args)
                }
                "sadd" => {
                    Self::is_in_hashlot(&args[0])?;
                    sadd(&mut self.hashslots, args)
                }
                "sunion" => {
                    for arg in &args{
                        Self::is_in_hashlot(arg)?;
                    }
                    sunion(&mut self.hashslots, args)
                }
                "sinter" => {
                    for arg in &args{
                        Self::is_in_hashlot(arg)?;
                    }
                    sinter(&mut self.hashslots, args)
                }
                "scard" => {
                    Self::is_in_hashlot(&args[0])?;
                    scard(& self.hashslots, args)
                }
                "sdiff" => {
                    for arg in &args{
                        Self::is_in_hashlot(arg)?;
                    }
                    sdiff(&mut self.hashslots, args)
                }
                "spop" => {
                    Self::is_in_hashlot(&args[0])?;
                    spop(&mut self.hashslots, args)
                }
                "smembers" => {
                    Self::is_in_hashlot(&args[0])?;
                    smember(&self.hashslots, args)
                }
                "smove" => {
                    Self::is_in_hashlot(&args[0])?;
                    Self::is_in_hashlot(&args[1])?;
                    smove(&mut self.hashslots, args)
                }
                "sismember" => {
                    Self::is_in_hashlot(&args[0])?;
                    sismember(&self.hashslots, args)
                }
                "srem" => {
                    Self::is_in_hashlot(&args[0])?;
                    srem(&mut self.hashslots, args)
                }
                "append" => {
                    Self::is_in_hashlot(&args[0])?;
                    append(&mut self.hashslots, args)
                }
                "set" => {
                    Self::is_in_hashlot(&args[0])?;
                    set(&mut self.hashslots, args)
                }
                "get" => {
                    Self::is_in_hashlot(&args[0])?;
                    get(&mut self.hashslots, args)
                }
                "getdel" => {
                    Self::is_in_hashlot(&args[0])?;
                    getdel(&mut self.hashslots, args)
                }
                "getrange" => {
                    Self::is_in_hashlot(&args[0])?;
                    getrange(&mut self.hashslots, args)
                }
                "getset" => {
                    Self::is_in_hashlot(&args[0])?;
                    getset(&mut self.hashslots, args)
                }
                "mset" => {
                    for i in 0..(args.len()-1){
                        if i&2 == 0 {
                            Self::is_in_hashlot(&args[i])?;
                        }
                    }
                    mset(&mut self.hashslots, args)
                }
                "mget" => {
                    for arg in &args{
                        Self::is_in_hashlot(arg)?;
                    }
                    mget(&mut self.hashslots, args)
                }
                "strlen" => {
                    Self::is_in_hashlot(&args[0])?;
                    strlen(&mut self.hashslots, args)
                }
                "incr" => {
                    Self::is_in_hashlot(&args[0])?;
                    incr(&mut self.hashslots, args)
                }
                "decr" => {
                    Self::is_in_hashlot(&args[0])?;
                    decr(&mut self.hashslots, args)
                }
                _ => Err(CommandError::InvalidCommand),
        }
    }

    pub fn is_in_hashlot(key: &String) -> Result<(), CommandError> {
        Ok(())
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
