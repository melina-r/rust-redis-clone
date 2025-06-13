use crate::commands::{cluster_commands::cluster, errors::CommandError, list_commands::list::*, set_commands::set::*, string_commands::string::*};
use crc16::{State, XMODEM};

use super::hash_encoding::redis_hash_encoding;
use chrono::Utc;
use cluster_protocol::message::Message;
use cluster_protocol::node_header::NodeHeader;
use cluster_protocol::message_data::MessageData;
use cluster_protocol::gossip_entry::GossipEntry;
use hashdata::HashData;
use std::{collections::{HashMap, HashSet, VecDeque}, io::{Read, Write}, net::Ipv4Addr, sync::{mpsc::{channel, Sender}, Arc, Mutex, MutexGuard}, thread::{self, sleep}, time};
use writer::writer::*;
use uuid::Uuid;
use std::net::{TcpListener, TcpStream};

type KnownNodesReference = Arc<Mutex<Vec<NeighborNode>>>;
type ReplicationStreamsReference = Arc<Mutex<Vec<Sender<u8>>>>;

const COMMANDS: &str = "lpush rpush lpop rpop lmove lset lindex linsert ltrim llen lrem lrange
                            sadd scard sismember smembers sunion sinter sdiff smove spop srem 
                            append get getdel getrange getset set strlen mget mset incr decr";
// #[derive(Debug, PartialEq)]
pub struct Node {
    hashslots: HashMap<String, HashData>,
    logger: Sender<Vec<u8>>,
    cluster_info: Arc<Mutex<ClusterInfo>>,
}   

pub struct ClusterInfo {
    node_id: Uuid,
    ip: Ipv4Addr,
    port: u16,
    config_epoch: u64,
    assigned_hashslots: (u16, u16),
    master_id: Option<Uuid>,
    master_port: Option<u16>,
    known_nodes: KnownNodesReference, 
    last_ping: u64,//String,
    last_pong: u64,//String,
    link_state: bool,
}

impl ClusterInfo {
    pub fn new(node_id: Uuid, ip: Ipv4Addr, port: u16, config_epoch: u64, assigned_hashslots: (u16, u16), master_id: Option<Uuid>, master_port: Option<u16>, known_nodes: KnownNodesReference, last_ping: u64, last_pong: u64, link_state: bool) -> Self {
        ClusterInfo { node_id, ip, port, config_epoch, assigned_hashslots, master_id, master_port, known_nodes, last_ping, last_pong, link_state }
    }

    pub fn check_hashslots(&self, hashslot_position: u16) -> bool{
        hashslot_position >= self.assigned_hashslots.0 && hashslot_position <= self.assigned_hashslots.1
    }
    
}
pub struct NeighborNode{
    id: Uuid,
    socket: TcpStream,
    assigned_hashslots: (u16, u16),
    last_ping_received: u64,
    last_ping_sent: u64,
    config_epoch: u64
}

impl NeighborNode {
    pub fn new(id: Uuid, socket: TcpStream, assigned_hashslots: (u16, u16), last_ping_received: u64, last_ping_sent: u64, config_epoch: u64) -> NeighborNode {
        NeighborNode { id, socket, assigned_hashslots, last_ping_received, last_ping_sent, config_epoch }
    }

    pub fn check_hashslots(&self, hashslot_position: u16) -> bool{
        hashslot_position >= self.assigned_hashslots.0 && hashslot_position <= self.assigned_hashslots.1
    }

    pub fn get_addr(&self) -> String {
        match self.socket.peer_addr() {
            Ok(addr) => format!("{}:{}", addr.ip(), addr.port()),
            Err(_) => String::new()
        }
    }

    pub fn get_addr_for_moved(&self) -> String {
        match self.socket.peer_addr() {
            Ok(addr) => format!("{}:{}", addr.ip(), addr.port()-10000),
            Err(_) => String::new()
        }
    }

    pub fn get_id(&self) -> Uuid {
        self.id
    }

    pub fn get_last_ping_received(&self) -> u64 {
        self.last_ping_received
    }

    pub fn send_mesage(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.socket.write_all(bytes)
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
        let mut node = Node { 
            hashslots,
            logger,
            cluster_info: Arc::new(Mutex::new(ClusterInfo::new(
                Uuid::new_v4(), // Genera un nuevo UUID para el nodo
                ip,
                port,
                0, // Config epoch inicial
                (starting_hashlot, finishing_hashlot), // Asignación de hashslots
                None, // Master ID inicial
                None, // Master port inicial
                Arc::new(Mutex::new(Vec::new())), // Inicializa known_nodes como un vector vacío
                Utc::now().timestamp_millis() as u64, // Último ping en milisegundos
                Utc::now().timestamp_millis() as u64, // Último pong en milisegundos
                false,
            ))) 
        };
        Self::connect_nodes(&mut node, ip, port);
        Self::send_ping(&mut node);
        Some(node)
    }

    pub fn get_cluster_info(&self) -> Arc<Mutex<ClusterInfo>> {
        self.cluster_info.clone()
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
        if let Ok(cluster) = self.cluster_info.lock(){
            return cluster.known_nodes.clone();
        } else {  // to do ARREGLAR MANEJO DE ERROR
            let logger = self.get_logger().clone();
            let log = "[ERR] No se pudo obtener el lock de known_nodes".to_string();
            Node::log_message(&logger, &log);
            return Arc::new(Mutex::new(Vec::new())); 
        }
    }

    pub fn connect_nodes(node: &mut Node, ip: Ipv4Addr, port: u16) {
        println!("CONNECT NODES");
        let logger = node.get_logger().clone();
        let listener = match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(err) => {
                let log = format!("[ERR] Error al abrir el stream de escucha para las conexiones al nodo: {}", err);
                Node::log_message(&logger, &log);
                return;
            }
        };

        let neighbors = node.get_neighbors_reference();
        let cluster_info_reference = node.cluster_info.clone();
        println!("LLegue aca");
        thread::spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(val) => {
                        let log = format!("[INFO] Conexion aceptada");
                        Node::log_message(&logger, &log);
                        let neighbors_clone = neighbors.clone();
                        let node_reference_clone: Arc<Mutex<ClusterInfo>> = cluster_info_reference.clone();
                        let logger_clone = logger.clone();

                        Node::handle_first_message( val, logger_clone, neighbors_clone, node_reference_clone);
                    }
                    Err(err) => {
                        let log = format!("[ERR] Error al aceptar conexión al nodo: {}", err);
                        Node::log_message(&logger, &log);
                        break;
                    }
                }
            }
        });
    }

    fn handle_first_message(mut stream: TcpStream, logger: Sender<Vec<u8>>, neighbors: KnownNodesReference, node: Arc<Mutex<ClusterInfo>>) {
        let mut buf = [0u8; 1024];
        println!("Tamos en handle first messageee");
        loop {
            match stream.read(&mut buf) {
                Ok(bytes_read) => {
                    if bytes_read == 0 {
                        let _ = logger.send(b"[WARN] Empty connection".to_vec());
                        return;
                    }

                    match Message::from_bytes(&buf[..bytes_read]) {
                        Ok(message) => {

                            let node_id = message.header.node_id;
                            let already_known = {
                                if let Ok(vec) = neighbors.lock() {
                                    vec.iter().any(|n| n.id == node_id)
                                } else {
                                    false
                                }
                            };

                            // Si es un MEET, agregamos el nodo

                            match message.data {
                                MessageData::Meet{..} => {
                                    if (already_known){
                                        let log = format!("[INFO] Llego un meet de un nodo ya conocido: {:?}", message.header.node_id);
                                        let _ = logger.send(log.into_bytes());
                                    } else {
                                        let neighbor = NeighborNode::new(
                                            message.header.node_id,
                                            stream.try_clone().expect("falló try_clone"), //TODO: sacar el expect
                                            message.header.assigned_hashslots, 
                                            0, 
                                            0, 
                                            message.header.config_epoch
                                        );
                                        if let Ok(mut vec) = neighbors.lock() {
                                            vec.push(neighbor);
                                            let log = format!("[INFO] Nodo agregado: {:?}", message.header.node_id);
                                            let _ = logger.send(log.into_bytes());

                                            let message_data = Node::build_pong_message(node.lock().unwrap());
                                            let bytes = message_data.serialize();
                                            stream.write_all(&bytes);

                                        }
                                    }
                                }

                                MessageData::Ping{..} => {
                                    if (!already_known){
                                        let log = format!("[WARN] Llegó un PING de un nodo desconocido: {:?}", message.header.node_id);
                                        let _ = logger.send(log.into_bytes());
                                    } else {
                                        let mut neighbors_guard = match neighbors.lock() {
                                            Ok(guard) => guard,
                                            Err(_) => {
                                                let _ = logger.send(b"[ERR] No se pudo lockear known_nodes".to_vec());
                                                return;
                                            }
                                        };

                                        if let Some(node_sender) = neighbors_guard.iter_mut().find(|n| n.id == message.header.node_id) {
                                            node_sender.last_ping_received = Utc::now().timestamp_millis() as u64;
                                            //node_sender.link_state = true;
                                            node_sender.config_epoch = message.header.config_epoch;

                                            let log = format!("[INFO] PING actualizado para nodo: {:?}", node_sender.id);
                                            let _ = logger.send(log.into_bytes());
                                        } else {
                                            let log = format!("[ERR] Error al obtener nodo conocido {:?}", message.header.node_id);
                                            let _ = logger.send(log.into_bytes());
                                        }
                                    }
                                }

                                _ => {

                                }
                            };
                        }
                        Err(e) => {
                            let log = format!("[ERR] Error parseando primer mensaje: {}", e);
                            let _ = logger.send(log.into_bytes());
                        }
                    }
                }
                Err(e) => {
                    let log = format!("[ERR] Error leyendo del stream: {}", e);
                    let _ = logger.send(log.into_bytes());
                }
            }
        }
    }

    pub fn send_ping(node: &mut Node) {
        let cluster_info = node.cluster_info.lock().unwrap();
        let message_data = Node::build_ping_message(cluster_info);
        let bytes = message_data.serialize();
        let neighbor_reference = node.get_neighbors_reference();
        let logger_reference = node.get_logger().clone();

        thread::spawn(move || {
            loop {
                if let Ok(mut neighbors) = neighbor_reference.lock() {
                    for neighbor in neighbors.iter_mut() {
                        if let Err(e) = neighbor.send_mesage(&bytes) {
                            let log = format!("[ERR] Error enviando PING a {}: {}", neighbor.get_addr(), e);
                            Node::log_message(&logger_reference, &log);
                        } else {
                            let log = format!("[INFO] PING enviado a {}", neighbor.get_addr());
                            Node::log_message(&logger_reference, &log);
                        }
                    }
                } else {
                    Node::log_message(&logger_reference, "[ERR] No se pudo obtener el lock de known_nodes");
                }

                sleep(time::Duration::from_millis(30000));
            }
        });
    }

    pub fn get_id(&self) -> Uuid {
        self.cluster_info.lock().unwrap().node_id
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
        if let Ok(mut vec) = self.get_neighbors_reference().lock() {
            vec.push(neighbor)
        }
    }

    pub fn execute_command(&mut self, command: String, args: Vec<String>) -> Result<Vec<u8>, CommandError>{
        if args.is_empty(){
            return Err(CommandError::InvalidArrayStringValue)
        }
        match command.as_str() {
                "lpush" => {
                    self.is_in_hashlot(&args[0])?;
                    lpush(&mut self.hashslots, args)
                }
                "rpush" => {
                    self.is_in_hashlot(&args[0])?;
                    rpush(&mut self.hashslots, args)
                }
                "lpop" => {
                    self.is_in_hashlot(&args[0])?;
                    lpop(&mut self.hashslots, args)
                }
                "rpop" => {
                    self.is_in_hashlot(&args[0])?;
                    rpop(&mut self.hashslots, args)
                }
                "lmove" => {
                    self.is_in_hashlot(&args[0])?;
                    self.is_in_hashlot(&args[1])?;
                    lmove(&mut self.hashslots, args)
                }
                "lset" => {
                    self.is_in_hashlot(&args[0])?;
                    lset(&mut self.hashslots, args)
                }
                "lindex" => {
                    self.is_in_hashlot(&args[0])?;
                    lindex(&mut self.hashslots, args)
                }
                "linsert" => {
                    self.is_in_hashlot(&args[0])?;
                    linsert(&mut self.hashslots, args)
                }
                "ltrim" => {
                    self.is_in_hashlot(&args[0])?;
                    ltrim(&mut self.hashslots, args)
                }
                "llen" => {
                    self.is_in_hashlot(&args[0])?;
                    llen(&mut self.hashslots, args)
                }
                "lrem" => {
                    self.is_in_hashlot(&args[0])?;
                    lrem(&mut self.hashslots, args)
                }
                "lrange" => {
                    self.is_in_hashlot(&args[0])?;
                    lrange(&mut self.hashslots, args)
                }
                "sadd" => {
                    self.is_in_hashlot(&args[0])?;
                    sadd(&mut self.hashslots, args)
                }
                "sunion" => {
                    for arg in &args{
                        self.is_in_hashlot(arg)?;
                    }
                    sunion(&mut self.hashslots, args)
                }
                "sinter" => {
                    for arg in &args{
                        self.is_in_hashlot(arg)?;
                    }
                    sinter(&mut self.hashslots, args)
                }
                "scard" => {
                    self.is_in_hashlot(&args[0])?;
                    scard(& self.hashslots, args)
                }
                "sdiff" => {
                    for arg in &args{
                        self.is_in_hashlot(arg)?;
                    }
                    sdiff(&mut self.hashslots, args)
                }
                "spop" => {
                    self.is_in_hashlot(&args[0])?;
                    spop(&mut self.hashslots, args)
                }
                "smembers" => {
                    self.is_in_hashlot(&args[0])?;
                    smember(&self.hashslots, args)
                }
                "smove" => {
                    self.is_in_hashlot(&args[0])?;
                    self.is_in_hashlot(&args[1])?;
                    smove(&mut self.hashslots, args)
                }
                "sismember" => {
                    self.is_in_hashlot(&args[0])?;
                    sismember(&self.hashslots, args)
                }
                "srem" => {
                    self.is_in_hashlot(&args[0])?;
                    srem(&mut self.hashslots, args)
                }
                "append" => {
                    self.is_in_hashlot(&args[0])?;
                    append(&mut self.hashslots, args)
                }
                "set" => {
                    self.is_in_hashlot(&args[0])?;
                    set(&mut self.hashslots, args)
                }
                "get" => {
                    self.is_in_hashlot(&args[0])?;
                    get(&mut self.hashslots, args)
                }
                "getdel" => {
                    self.is_in_hashlot(&args[0])?;
                    getdel(&mut self.hashslots, args)
                }
                "getrange" => {
                    self.is_in_hashlot(&args[0])?;
                    getrange(&mut self.hashslots, args)
                }
                "getset" => {
                    self.is_in_hashlot(&args[0])?;
                    getset(&mut self.hashslots, args)
                }
                "mset" => {
                    for i in 0..(args.len()-1){
                        if i&2 == 0 {
                            self.is_in_hashlot(&args[i])?;
                        }
                    }
                    mset(&mut self.hashslots, args)
                }
                "mget" => {
                    for arg in &args{
                        self.is_in_hashlot(arg)?;
                    }
                    mget(&mut self.hashslots, args)
                }
                "strlen" => {
                    self.is_in_hashlot(&args[0])?;
                    strlen(&mut self.hashslots, args)
                }
                "incr" => {
                    self.is_in_hashlot(&args[0])?;
                    incr(&mut self.hashslots, args)
                }
                "decr" => {
                    self.is_in_hashlot(&args[0])?;
                    decr(&mut self.hashslots, args)
                }
                _ => Err(CommandError::InvalidCommand),
        }
    }

    pub fn is_in_hashlot(&self, key: &String) -> Result<(), CommandError> {
        let slot_position = match Self::search_hashtag(key){
            Some(hashtag) => State::<XMODEM>::calculate(hashtag.as_bytes()) & 16383,
            None => State::<XMODEM>::calculate(key.as_bytes()) & 16383,
        };
        match self.cluster_info.lock(){
            Ok(cluster_info) => match cluster_info.check_hashslots(slot_position){
                true => Ok(()),
                false => Err(Self::moved(cluster_info.known_nodes.clone(), slot_position)),
            },
            Err(_) => Err(CommandError::InvalidNodeClusterMessage),
        }
        
    }

    pub fn search_hashtag(key: &String) -> Option<String>{
        let mut key = key.clone();
        match key.find('{') {
            Some(open_bracket) => {let mut substr = key.split_off(open_bracket+1);
                match substr.find('}'){
                    Some(close_bracket) => {let _ = substr.split_off(close_bracket);
                        println!("{substr}");
                    return Some(substr)}
                    None => return None,
            }},
            None => return None,
        }
    }

    pub fn moved(neighbors_reference: KnownNodesReference, slot_position: u16) -> CommandError{
        match neighbors_reference.lock(){
            Ok(neighbor_vector) => match neighbor_vector[0].check_hashslots(slot_position){
                true => CommandError::MovedError(slot_position, neighbor_vector[0].get_addr_for_moved()),
                false => CommandError::InvalidNodeClusterMessage,

            }
            Err(_) => CommandError::InvalidNodeClusterMessage,
        }

    }

    pub fn build_meet_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
        let header = NodeHeader::new(
            clusterinfo.node_id,
            clusterinfo.ip,
            clusterinfo.port,
            clusterinfo.config_epoch,
            clusterinfo.assigned_hashslots,
            1,
            clusterinfo.master_id, // si usás u32 también
            clusterinfo.master_port,
        );

        // Podés mandarte vos mismo como gossip si querés testear
        let self_gossip = GossipEntry::new(
            clusterinfo.node_id,
            clusterinfo.ip,
            clusterinfo.port,
            0,
            0,
        );

        let data = MessageData::new_meet(vec![self_gossip]);

        Message { header, data }
    }

    pub fn build_pong_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
        let header = NodeHeader::new(
            clusterinfo.node_id,
            clusterinfo.ip,
            clusterinfo.port,
            clusterinfo.config_epoch,
            clusterinfo.assigned_hashslots,
            1,
            clusterinfo.master_id, // si usás u32 también
            clusterinfo.master_port,
        );

        // Podés mandarte vos mismo como gossip si querés testear
        let self_gossip = GossipEntry::new(
            clusterinfo.node_id,
            clusterinfo.ip,
            clusterinfo.port,
            0,
            0,
        );

        let data = MessageData::new_pong(vec![self_gossip]);

        Message { header, data }
    }

    pub fn build_ping_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
        let header = NodeHeader::new(
            clusterinfo.node_id,
            clusterinfo.ip,
            clusterinfo.port,
            clusterinfo.config_epoch,
            clusterinfo.assigned_hashslots,
            1,
            clusterinfo.master_id, // si usás u32 también
            clusterinfo.master_port,
        );

        // Podés mandarte vos mismo como gossip si querés testear
        let self_gossip = GossipEntry::new(
            clusterinfo.node_id,
            clusterinfo.ip,
            clusterinfo.port,
            0,
            0,
        );

        let data = MessageData::new_ping(vec![self_gossip]);

        Message { header, data }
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
