use crate::node::{
    cluster_info::{ClusterInfo, ClusterInfoReference, KnownNodesReference},
    master::Master,
    neighbor_node::NeighborNode,
    replica::Replica,
};

use super::hash_encoding::redis_hash_encoding;
use chrono::Utc;
use cluster_protocol::gossip_entry::GossipEntry;
use cluster_protocol::message::Message;
use cluster_protocol::message_data::MessageData;
use cluster_protocol::node_header::NodeHeader;
use hashdata::HashData;
use std::net::{TcpListener, TcpStream};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::Ipv4Addr,
    sync::{Arc, Mutex, MutexGuard, mpsc::Sender},
    thread::{self, sleep},
    time,
};
use uuid::Uuid;
use writer::writer::*;

type ReplicasReference = Arc<Mutex<Vec<Replica>>>;

// #[derive(Debug, PartialEq)]
pub struct Node {
    hashslots: HashMap<String, HashData>,
    logger: Sender<Vec<u8>>,
    cluster_info: ClusterInfoReference,
    replicas: ReplicasReference,
}

#[allow(dead_code)]
impl Node {
    pub fn new(
        port: u16,
        ip: Ipv4Addr,
        starting_hashlot: u16,
        finishing_hashlot: u16,
        logger: Sender<Vec<u8>>,
        master_ip: Option<Ipv4Addr>,
        master_port: Option<u16>,
    ) -> Option<Node> {
        let hashslots: HashMap<String, HashData> = HashMap::new();
        let master = if let Some(ip) = master_ip {
            master_port.map(|master_port| Master::new(ip, master_port, Uuid::nil()))
        } else {
            None
        };
        let mut node = Node {
            hashslots,
            logger,
            cluster_info: Arc::new(Mutex::new(ClusterInfo::new(
                Uuid::new_v4(), // Genera un nuevo UUID para el nodo
                ip,
                port,
                0,                                     // Config epoch inicial
                (starting_hashlot, finishing_hashlot), // Asignación de hashslots
                master,                                // Master port inicial
                Arc::new(Mutex::new(Vec::new())), // Inicializa known_nodes como un vector vacío
                Utc::now().timestamp_millis() as u64, // Último ping en milisegundos
                Utc::now().timestamp_millis() as u64, // Último pong en milisegundos
                false,
            ))),
            replicas: Arc::new(Mutex::new(Vec::new())),
        };
        
        Self::connect_nodes(&mut node, ip, port);
        let replication_port = port + 1000; // Asignamos un puerto diferente para las réplicas
        if master_ip.is_none() {
            Self::connect_replicas(&mut node, ip, replication_port);
        }

        Self::send_ping(&mut node);
        Some(node)
    }

    pub fn get_cluster_info(&self) -> Arc<Mutex<ClusterInfo>> {
        self.cluster_info.clone()
    }

    pub fn set_master_id(&mut self, master_id: Uuid) {
        let mut cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return;
            }
        };
        cluster_info.set_master_id(master_id);
    }

    pub fn set_master_ip(&mut self, master_ip: Ipv4Addr) {
        let mut cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return;
            }
        };
        cluster_info.set_master_ip(master_ip);
    }

    pub fn set_master_port(&mut self, master_port: u16) {
        let mut cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return;
            }
        };
        cluster_info.set_master_port(master_port);
    }

    pub fn is_master(&self) -> bool {
        let cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return false;
            }
        };
        cluster_info.get_master_id().is_none()
    }

    pub fn get_master_addr(&self) -> Option<String> {
        let cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return None;
            }
        };
        cluster_info
            .get_master_ip()
            .map(|ip| format!("{}:{}", ip, cluster_info.get_master_port().unwrap_or(0)))
    }

    pub fn get_master_ipv4(&self) -> Option<Ipv4Addr> {
        let cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return None;
            }
        };
        cluster_info.get_master_ip()
    }

    pub fn get_master_port(&self) -> Option<u16> {
        let cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return None;
            }
        };
        cluster_info.get_master_port()
    }

    pub fn get_logger(&mut self) -> &Sender<Vec<u8>> {
        &self.logger
    }

    pub fn log_message(logger: &Sender<Vec<u8>>, message: &str) {
        if let Err(err) = logger.send(message.as_bytes().to_vec()) {
            println!("ERROR ENVIANDO AL LOG: {}", err); // TODO: manejar el error del logger
        };
    }

    pub fn get_neighbors_reference(&mut self) -> KnownNodesReference {
        if let Ok(cluster) = self.cluster_info.lock() {
            cluster.get_known_nodes()
        } else {
            // to do ARREGLAR MANEJO DE ERROR
            let logger = self.get_logger().clone();
            let log = "[ERR] No se pudo obtener el lock de known_nodes".to_string();
            Node::log_message(&logger, &log);
            Arc::new(Mutex::new(Vec::new()))
        }
    }

    pub fn get_replicas_reference(&mut self) -> ReplicasReference {
        self.replicas.clone()
    }

    pub fn broadcast_command(&mut self, command: &[u8]) {
        if !self.is_master() {
            return;
        }

        let replicas = self.get_replicas_reference();

        if let Ok(mut replicas_guard) = replicas.lock() {
            for replica in replicas_guard.iter_mut() {
                if let Err(e) = replica.tx_command(command) {
                    let log = format!(
                        "[ERR] Error enviando comando a replica {}: {}",
                        replica.get_node_id(),
                        e
                    );
                    Node::log_message(self.get_logger(), &log);
                } else {
                    let log = format!("[INFO] Comando enviado a replica {}", replica.get_node_id());
                    Node::log_message(self.get_logger(), &log);
                }
            }
        } else {
            Node::log_message(
                self.get_logger(),
                "[ERR] No se pudo obtener el lock de replicas",
            );
        }
    }

    pub fn handle_cluster_bus(
        stream: TcpStream,
        logger: Sender<Vec<u8>>,
        neighbors: KnownNodesReference,
        cluster: ClusterInfoReference,
    ) {
        thread::spawn(move || {
            Node::log_message(&logger, "[INFO] Conexion aceptada");
            let neighbors_clone = neighbors.clone();
            let node_reference_clone: Arc<Mutex<ClusterInfo>> = cluster.clone();
            let logger_clone = logger.clone();

            Node::handle_messages(stream, logger_clone, neighbors_clone, node_reference_clone);
        });
    }

    pub fn connect_to_master(node: &mut Node, ip: Ipv4Addr, port: u16) -> Option<TcpStream> {
        let logger = node.get_logger().clone();
        let addr = format!("{}:{}", ip, port);
        Node::log_message(
            &logger,
            &format!("[INFO] Abriendo un socket para el master en {}", addr),
        );

        let mut stream = match TcpStream::connect((ip, port)) {
            Ok(value) => value,
            Err(err) => {
                let log = format!("[ERR] Error al conectar al master: {}", err);
                Node::log_message(&logger, &log);
                return None;
            }
        };

        let message_data = Node::build_meet_message(node.get_cluster_info().lock().unwrap());
        let bytes = message_data.serialize();
        if let Err(err) = stream.write_all(&bytes) {
            let log = format!("[ERR] Error enviando mensaje de meet al master: {}", err);
            Node::log_message(&logger, &log);
            return None;
        }

        Some(stream)
    }

    pub fn connect_replicas(node: &mut Node, ip: Ipv4Addr, port: u16) {
        let logger = node.get_logger().clone();
        let addr = format!("{}:{}", ip, port);
        Node::log_message(
            &logger,
            &format!("[INFO] Abriendo un socket para replicas en {}", addr),
        );

        let listener = match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(err) => {
                let log = format!(
                    "[ERR] Error al abrir el stream de escucha para las conexiones al nodo: {}",
                    err
                );
                Node::log_message(&logger, &log);
                return;
            }
        };

        let replicas = node.get_replicas_reference();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let logger_clone = logger.clone();
                let replicas_clone = replicas.clone();

                if let Ok(mut value) = stream {
                    let mut buf = [0u8; 1024];
                    match value.read(&mut buf) {
                        Ok(bytes_read) => {
                            if bytes_read == 0 {
                                Node::log_message(&logger_clone, "[WARN] Empty connection");
                                continue;
                            }

                            match Message::from_bytes(&buf[..bytes_read]) {
                                Ok(message) => match message.data {
                                    MessageData::Meet { .. } => {
                                        let new_replica = Replica::new(
                                            &(message.header.ip.to_string()
                                                + ":"
                                                + &message.header.port.to_string()),
                                            message.header.node_id,
                                        );

                                        replicas_clone.lock().unwrap().push(new_replica.unwrap());
                                        Node::log_message(
                                            &logger_clone,
                                            &format!(
                                                "[INFO] Nueva replica agregada: {}",
                                                message.header.node_id
                                            ),
                                        );
                                    }
                                    _ => {
                                        Node::log_message(
                                            &logger_clone,
                                            "[ERR] Mensaje recibido no es un MEET",
                                        );
                                        continue;
                                    }
                                },
                                Err(e) => {
                                    Node::log_message(
                                        &logger_clone,
                                        &format!("[ERR] Error parseando mensaje de replica: {}", e),
                                    );
                                    continue;
                                }
                            }

                            bytes_read
                        }
                        Err(err) => {
                            Node::log_message(
                                &logger_clone,
                                &format!("[ERR] Error reading from stream: {}", err),
                            );
                            continue;
                        }
                    };
                } else {
                    Node::log_message(
                        &logger,
                        "[ERR] Hubo un error al recibir la conexión de un nodo.",
                    );
                }
            }
        });
    }

    pub fn connect_nodes(node: &mut Node, ip: Ipv4Addr, port: u16) {
        let logger = node.get_logger().clone();
        let listener = match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(err) => {
                let log = format!(
                    "[ERR] Error al abrir el stream de escucha para las conexiones al nodo: {}",
                    err
                );
                Node::log_message(&logger, &log);
                return;
            }
        };

        let neighbors = node.get_neighbors_reference();
        let cluster_info_reference = node.cluster_info.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let logger_clone = logger.clone();
                let neighbors_clone = neighbors.clone();
                let cluster_clone = cluster_info_reference.clone();

                if let Ok(value) = stream {
                    Node::handle_cluster_bus(value, logger_clone, neighbors_clone, cluster_clone);
                } else {
                    Node::log_message(
                        &logger,
                        "[ERR] Hubo un error al recibir la conexión de un nodo.",
                    );
                }
            }
        });
    }

    /// Crea un nuevo nodo vecino a partir del header del mensaje recibido.
    /// Lo agrega a la lista de nodos conocidos y le envía un PONG al nodo
    fn handle_meet_message(
        header: &NodeHeader,
        logger: &Sender<Vec<u8>>,
        mut stream: &TcpStream,
        neighbors: KnownNodesReference,
        cluster: ClusterInfoReference,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let stream_neighbor = match stream.try_clone() {
            Ok(value) => value,
            Err(e) => {
                let log = format!("[ERR] Error al clonar el stream: {}", e);
                let _ = logger.send(log.into_bytes());
                return Err(Box::new(e));
            }
        };

        let neighbor = NeighborNode::from_header(
            header,
            &header.ip.to_string(),
            header.port,
            &stream_neighbor,
        )?;

        // Lo siguiente agrega la replica y le manda un pong
        if let Ok(mut vec) = neighbors.lock() {
            vec.push(neighbor);
            let log = format!("[INFO] Nodo agregado: {:?}", header.node_id);
            let _ = logger.send(log.into_bytes());

            if let Ok(cluster_info) = cluster.lock() {
                let message_data = Node::build_pong_message(cluster_info);
                let bytes = message_data.serialize();
                let _ = stream.write_all(&bytes);
            }
        }

        Ok(())
    }

    /// Busca en la lista de nodos conocidos el nodo que envió el MEET mediante
    /// su ID. Actualiza su último PING recibido y su config_epoch. Al finalizar
    /// envía un PONG.  
    fn handle_ping_message(
        header: &NodeHeader,
        mut stream: &TcpStream,
        logger: &Sender<Vec<u8>>,
        neighbors: KnownNodesReference,
        cluster: ClusterInfoReference,
    ) {
        let mut neighbors_guard = match neighbors.lock() {
            Ok(guard) => guard,
            Err(_) => {
                Node::log_message(logger, "[ERR] No se pudo lockear known_nodes");
                return;
            }
        };

        if let Some(node_sender) = neighbors_guard
            .iter_mut()
            .find(|n| n.get_id() == header.node_id)
        {
            node_sender.set_last_ping_received(Utc::now().timestamp_millis() as u64);
            //node_sender.link_state = true;
            node_sender.set_config_epoch(header.config_epoch);

            let log = format!(
                "[INFO] PING actualizado para nodo: {:?}",
                node_sender.get_id()
            );
            Node::log_message(logger, &log);

            let message_data = Node::build_pong_message(cluster.lock().unwrap());
            let bytes = message_data.serialize();
            let _ = stream.write_all(&bytes);
        } else {
            let log = format!("[ERR] Error al obtener nodo conocido {:?}", header.node_id);
            Node::log_message(logger, &log);
        }
    }

    /// Busca en la lista de nodos conocidos el nodo que envió el PONG mediante
    /// su ID, actualiza su último PING recibido y su config_epoch.
    fn handle_pong_message(
        header: &NodeHeader,
        logger: &Sender<Vec<u8>>,
        neighbors: KnownNodesReference,
    ) {
        let mut neighbors_guard = match neighbors.lock() {
            Ok(guard) => guard,
            Err(_) => {
                let _ = logger.send(b"[ERR] No se pudo lockear known_nodes".to_vec());
                return;
            }
        };

        if let Some(node_sender) = neighbors_guard
            .iter_mut()
            .find(|n| n.get_id() == header.node_id)
        {
            node_sender.set_last_ping_received(Utc::now().timestamp_millis() as u64);
            //node_sender.link_state = true;
            node_sender.set_config_epoch(header.config_epoch);

            let log = format!("[INFO] PONG recibido de nodo: {:?}", node_sender.get_id());
            Node::log_message(logger, &log);
        } else {
            let log = format!("[ERR] Error al obtener nodo conocido {:?}", header.node_id);
            Node::log_message(logger, &log);
        }
    }

    fn match_message_data(
        message: &Message,
        neighbors: KnownNodesReference,
        stream: &TcpStream,
        cluster: ClusterInfoReference,
        logger: &Sender<Vec<u8>>,
    ) {
        match message.data {
            MessageData::Meet { .. } => {
                if Node::handle_meet_message(
                    &message.header,
                    logger,
                    stream,
                    neighbors.clone(),
                    cluster.clone(),
                )
                .is_err()
                {
                    let log = format!(
                        "[ERR] Error manejando el mensaje MEET de {:?}",
                        message.header.node_id
                    );
                    Node::log_message(logger, &log);
                }
            }

            MessageData::Ping { .. } => {
                Node::handle_ping_message(
                    &message.header,
                    stream,
                    logger,
                    neighbors.clone(),
                    cluster.clone(),
                );
            }

            MessageData::Pong { .. } => {
                Node::handle_pong_message(&message.header, logger, neighbors.clone());
            }

            _ => {
                println!("MENSAJE DESCONOCIDO")
            }
        };
    }

    /// Si llega un mensaje de un nodo conocido y es un MEET o si es un nodo
    /// desconocido y es un PING o PONG, lo ignoramos porque probablemente
    /// haya un error.
    fn ignore_message(
        neighbors: KnownNodesReference,
        node_id: Uuid,
        message: &Message,
        logger: &Sender<Vec<u8>>,
    ) -> bool {
        let already_known = {
            if let Ok(vec) = neighbors.lock() {
                vec.iter().any(|n| n.get_id() == node_id)
            } else {
                false
            }
        };

        match message.data {
            MessageData::Meet { .. } => {
                if already_known {
                    let log = format!(
                        "[INFO] Llego un meet de un nodo ya conocido: {:?}",
                        message.header.node_id
                    );
                    let _ = logger.send(log.into_bytes());
                    return true;
                }
            }

            MessageData::Ping { .. } | MessageData::Pong { .. } => {
                if !already_known {
                    let log = format!(
                        "[WARN] Llegó un PING-PONG de un nodo desconocido: {:?}",
                        message.header.node_id
                    );
                    let _ = logger.send(log.into_bytes());
                    return true;
                }
            }

            _ => return false,
        };

        false
    }

    /// Mantiene un loop infinito leyendo mensajes del stream de un nodo
    /// en particular. Si el mensaje es un MEET, PING o PONG, lo maneja
    /// de acuerdo a su tipo.
    pub fn handle_messages(
        mut stream: TcpStream,
        logger: Sender<Vec<u8>>,
        neighbors: KnownNodesReference,
        cluster: Arc<Mutex<ClusterInfo>>,
    ) {
        let mut buf = [0u8; 1024];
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

                            if Node::ignore_message(neighbors.clone(), node_id, &message, &logger) {
                                continue;
                            }

                            Node::match_message_data(
                                &message,
                                neighbors.clone(),
                                &stream,
                                cluster.clone(),
                                &logger,
                            );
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
                        if let Err(err) = neighbor.send_mesage(&bytes) {
                            let log = format!(
                                "[ERR] Error enviando PING a {}: {}",
                                neighbor.get_addr(),
                                err
                            );
                            Node::log_message(&logger_reference, &log);
                        } else {
                            let log = format!("[INFO] PING enviado a {}", neighbor.get_addr());
                            Node::log_message(&logger_reference, &log);
                        }
                    }
                } else {
                    Node::log_message(
                        &logger_reference,
                        "[ERR] No se pudo obtener el lock de known_nodes",
                    );
                }

                sleep(time::Duration::from_millis(30000));
            }
        });
    }

    pub fn get_id(&self) -> Uuid {
        if let Ok(cluster) = self.cluster_info.lock() {
            cluster.get_node_id()
        } else {
            Uuid::nil()
        }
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
        if let Ok(mut vec) = self.get_neighbors_reference().lock() {
            vec.push(neighbor)
        }
    }

    fn build_header(clusterinfo: &MutexGuard<ClusterInfo>) -> NodeHeader {
        NodeHeader::new(
            clusterinfo.get_node_id(),
            clusterinfo.get_ip(),
            clusterinfo.get_port(),
            clusterinfo.get_config_epoch(),
            clusterinfo.get_assigned_hashslots(),
            1,
            clusterinfo.get_master_id(), // si usás u32 también
            clusterinfo.get_master_ip(),
            clusterinfo.get_master_port(),
        )
    }

    fn build_gossip_entry(clusterinfo: &MutexGuard<ClusterInfo>) -> GossipEntry {
        GossipEntry::new(
            clusterinfo.get_node_id(),
            clusterinfo.get_ip(),
            clusterinfo.get_port(),
            0, // last_ping
            0, // last_pong
        )
    }

    pub fn build_meet_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
        let header = Node::build_header(&clusterinfo);

        // Podés mandarte vos mismo como gossip si querés testear
        let self_gossip = Node::build_gossip_entry(&clusterinfo);

        let data = MessageData::new_meet(vec![self_gossip]);

        Message { header, data }
    }

    pub fn build_pong_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
        let header = Node::build_header(&clusterinfo);

        // Podés mandarte vos mismo como gossip si querés testear
        let self_gossip = Node::build_gossip_entry(&clusterinfo);

        let data = MessageData::new_pong(vec![self_gossip]);

        Message { header, data }
    }

    pub fn build_ping_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
        let header = Node::build_header(&clusterinfo);

        // Podés mandarte vos mismo como gossip si querés testear
        let self_gossip = Node::build_gossip_entry(&clusterinfo);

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
