use crate::{
    logs::{log_error, log_info},
    node::{
        cluster_bus::{self, ReplicasReference},
        cluster_info::{ClusterInfo, ClusterInfoReference, KnownNodesReference},
        master::Master,
        neighbor_node::NeighborNode,
    },
};

use super::hash_encoding::redis_hash_encoding;
use chrono::Utc;
use hashdata::HashData;
use std::net::{TcpListener, TcpStream};
use std::{
    collections::HashMap,
    io::Write,
    net::Ipv4Addr,
    sync::{Arc, Mutex, mpsc::Sender},
    thread,
};
use uuid::Uuid;
use writer::writer::*;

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

        cluster_bus::send_ping(&mut node);
        Some(node)
    }

    /// Obtiene una referencia a la información del clúster, para esto hace un
    /// clone del Arc<Mutex<ClusterInfo>> que es atributo del nodo.
    /// Para acceder a la información del clúster, se debe hacer un lock al Mutex.
    pub fn get_cluster_info(&self) -> Arc<Mutex<ClusterInfo>> {
        self.cluster_info.clone()
    }

    pub fn set_master_id(&mut self, master_id: Uuid) {
        let logger = self.get_logger().clone();
        let mut cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                log_error!(
                    &logger,
                    "No se pudo obtener el lock de cluster_info para set_master_id"
                );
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

    /// Verifica si el nodo actual es master, si lo es su master_id será None.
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

    /// Si es un nodo replica retorna el address del master como un string con el formato "ip:port".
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

    /// Si es un nodo replica retorna el ip del master como un Ipv4Addr. Solo el ip.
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

    /// Si es un nodo replica retorna el puerto del master como un u16.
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

    /// Retorna una referencia al logger del nodo. Para usarlo se debe hacer un clone.
    pub fn get_logger(&mut self) -> &Sender<Vec<u8>> {
        &self.logger
    }

    pub fn get_neighbors_reference(&mut self) -> KnownNodesReference {
        if let Ok(cluster) = self.cluster_info.lock() {
            cluster.get_known_nodes()
        } else {
            // to do ARREGLAR MANEJO DE ERROR
            let logger = self.get_logger().clone();
            log_error!(
                &logger,
                "No se pudo obtener el lock de cluster_info para known_nodes"
            );
            Arc::new(Mutex::new(Vec::new()))
        }
    }

    pub fn get_replicas_reference(&mut self) -> ReplicasReference {
        self.replicas.clone()
    }

    /// Envía un comando a todos los channels de las réplicas si el nodo es master.
    /// Si no es master, no hace nada.
    pub fn broadcast_command(&mut self, command: &[u8]) {
        if !self.is_master() {
            return;
        }

        let replicas = self.get_replicas_reference();

        if let Ok(mut replicas_guard) = replicas.lock() {
            for replica in replicas_guard.iter_mut() {
                if let Err(e) = replica.tx_command(command) {
                    log_error!(
                        self.get_logger(),
                        "Error enviando comando a replica {}: {}",
                        replica.get_node_id(),
                        e
                    );
                } else {
                    log_info!(
                        self.get_logger(),
                        "Comando enviado a replica {}",
                        replica.get_node_id()
                    );
                }
            }
        } else {
            log_error!(self.get_logger(), "No se pudo obtener el lock de replicas");
        }
    }

    pub fn connect_to_master(node: &mut Node, ip: Ipv4Addr, port: u16) -> Option<TcpStream> {
        let logger = node.get_logger().clone();
        let addr = format!("{}:{}", ip, port);
        log_info!(&logger, "Abriendo un socket para el master en {}", addr);

        let mut stream = match TcpStream::connect((ip, port)) {
            Ok(value) => value,
            Err(err) => {
                log_error!(&logger, "Error al conectar al master: {}", err);
                return None;
            }
        };

        let message_data = cluster_bus::build_meet_message(node.get_cluster_info().lock().unwrap());
        let bytes = message_data.serialize();
        if let Err(err) = stream.write_all(&bytes) {
            log_error!(&logger, "Error enviando mensaje de meet al master: {}", err);
            return None;
        }

        Some(stream)
    }

    pub fn connect_replicas(node: &mut Node, ip: Ipv4Addr, port: u16) {
        let logger = node.get_logger().clone();
        let addr = format!("{}:{}", ip, port);
        log_info!(&logger, "Abriendo un socket para replicas en {}", addr);

        let listener = match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(err) => {
                log_error!(
                    &logger,
                    "Error al abrir el stream de escucha para las conexiones al nodo: {}",
                    err
                );
                return;
            }
        };

        let replicas = node.get_replicas_reference();
        thread::spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let replicas_clone = replicas.clone();
                        let logger_clone = logger.clone();
                        cluster_bus::handle_replicas(&logger_clone, stream, replicas_clone);
                    }
                    Err(err) => {
                        let logger_clone = logger.clone();
                        log_error!(
                            &logger_clone,
                            "Hubo un error al recibir la conexión de una replica: {}",
                            err
                        );
                        continue;
                    }
                }
            }
        });
    }

    pub fn connect_nodes(node: &mut Node, ip: Ipv4Addr, port: u16) {
        let logger = node.get_logger().clone();
        let listener = match TcpListener::bind((ip, port)) {
            Ok(stream) => stream,
            Err(err) => {
                log_error!(&logger, "Error al abrir el stream de escucha: {}", err);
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
                    cluster_bus::handle_cluster_bus(
                        value,
                        logger_clone,
                        neighbors_clone,
                        cluster_clone,
                    );
                } else {
                    log_error!(&logger, "Hubo un error al recibir la conexión de un nodo.");
                }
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
