use crate::commands::cluster_commands::cluster::{launch_receive_thread, recv_pong};
use crate::commands::{
    errors::CommandError, list_commands::list::*, set_commands::set::*, string_commands::string::*,
};
use crate::logs::log_debug;
use crate::{
    logs::{log_error, log_info},
    node::{
        cluster_bus,
        cluster_info::{ClusterInfo, ClusterInfoReference},
        master::Master,
        neighbor_node::NeighborNode,
    },
};
use crc16::{State, XMODEM};
use encrypted_connection::encryption::encrypt_message;
use protocol::serializer::Serializer;

use super::hash_encoding::redis_hash_encoding;
use hashdata::HashData;

use std::net::{TcpListener, TcpStream};
use std::sync::MutexGuard;
use std::{
    collections::HashMap,
    io::Write,
    net::Ipv4Addr,
    sync::{Arc, Mutex, mpsc::Sender},
    thread::{self},
};
use uuid::Uuid;
use writer::writer::*;

const COMMANDS: &str = "lpush rpush lpop rpop lmove lset lindex linsert ltrim llen lrem lrange
                            sadd scard sismember smembers sunion sinter sdiff smove spop srem
                            append get getdel getrange getset set strlen mget mset incr decr";

const READ_COMMANDS: &str =
    "lindex lrange llen smembers sunion sinter sdiff get getrange mget scard sismember publish";

pub struct Node {
    hashslots: HashMap<String, HashData>,
    logger: Sender<Vec<u8>>,
    cluster_info: ClusterInfoReference,
    json_file: String,
}

#[allow(dead_code)]
impl Node {
    pub fn new(
        port: u16,
        ip: Ipv4Addr,
        starting_hashlot: u16,
        finishing_hashlot: u16,
        logger: Sender<Vec<u8>>,
        master: Option<Master>,
        json_file: String,
    ) -> Option<Node> {
        let hashslots: HashMap<String, HashData> = HashMap::new();
        let is_master = master.is_none();

        let mut node = Node {
            hashslots,
            logger,
            cluster_info: Arc::new(Mutex::new(ClusterInfo::new(
                Uuid::new_v4(), // Genera un nuevo UUID para el nodo
                ip,
                port,
                (starting_hashlot, finishing_hashlot), // Asignación de hashslots
                master,                                // Master inicial
            ))),
            json_file,
        };

        Self::connect_nodes(&mut node, ip, port);
        let replication_port = port + 1000; // Asignamos un puerto diferente para las réplicas
        if is_master {
            let logger_clone = node.get_logger().clone();
            let cluster_info = node.get_cluster_info().clone();
            Self::connect_replicas(cluster_info, logger_clone, ip, replication_port);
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

    pub fn set_assigned_hashslots(&mut self, assigned_hashslots: (u16, u16)) {
        let mut cluster_info = match self.cluster_info.lock() {
            Ok(info) => info,
            Err(_) => {
                // manejar error
                return;
            }
        };
        cluster_info.set_assigned_hashslots(assigned_hashslots);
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
        let master_ip = cluster_info.get_master_ip();
        let master_port = cluster_info.get_master_port();
        if let Some(ip) = master_ip {
            if let Some(port) = master_port {
                return Some(format!("{}:{}", ip, port));
            }
        }
        None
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

    fn split_buffer(buffer: &str) -> Vec<String> {
        let args = String::from(buffer);
        let mut vec_args: Vec<String> = Vec::new();
        let args_as_chars: Vec<char> = args.chars().collect();
        let mut reading_quoted_value = false;
        let mut reading_arg = false;
        let mut iter = 0;
        for char in args_as_chars {
            match !char.is_whitespace() || reading_quoted_value {
                true => {
                    if !reading_arg {
                        reading_arg = true;
                        let new_word = String::new();
                        vec_args.push(new_word);
                        iter += 1;
                    }
                    if char == '"' {
                        reading_quoted_value = !reading_quoted_value;
                    } else {
                        vec_args[iter - 1].push(char);
                    }
                }
                false => {
                    reading_arg = false;
                }
            }
        }
        vec_args
    }

    pub fn connect_and_send_publish(
        neighbor: &NeighborNode,
        data: &[String],
        logger: &Sender<Vec<u8>>,
        is_master: bool,
    ) {
        let ip = neighbor.get_ip();
        let mut port = neighbor.get_port() - 10000;
        if is_master {
            port -= 1000; // Ajustamos el puerto si es un master porque la replica tiene la ip 173X9 del master
        }

        // la dirección del cluster es 163X9 para masters y 163X8 - 163X7 para réplicas
        // la dirección de los clientes es 63X9 para masters y 63X8 - 63X7 para réplicas
        let addr = format!("{}:{}", ip, port);
        log_debug!(logger, "Conectando al nodo vecino {}", &addr);

        let mut new_data = data.to_vec();
        new_data[0] = "publish_nb".to_string(); // Cambiamos el comando a publish_nb para que no se cree un loop infinito
        let command = new_data.join(" ");
        let serializer = Serializer::new();
        let command_bytes = serializer.serialize_bulk_strings_array(&Node::split_buffer(&command));
        match TcpStream::connect(&addr) {
            Ok(mut stream) => {
                if let Err(e) = stream.write_all(&command_bytes) {
                    log_error!(logger, "Error al enviar publish a {}: {}", &addr, e);
                } else {
                    log_info!(logger, "Publish enviado a {} - COMANDO: {}", &addr, String::from_utf8_lossy(&command_bytes));
                }
            }
            Err(e) => {
                log_error!(logger, "Error al conectar con {}: {}", &addr, e);
            }
        }
    }

    pub fn broadcast_publish(
        &mut self,
        data: &[String],
        logger: &Sender<Vec<u8>>,
    ) {
        // Nos vamos a conectar a todos los nodos vecinos como clientes y enviar el publish

        if let Ok(cluster) = self.cluster_info.lock() {
            for neighbor in cluster.get_known_nodes().iter() {
                let mut is_master = false;
                if cluster.get_master_port() == Some(neighbor.get_port()) {
                    is_master = true;
                }
                Node::connect_and_send_publish(neighbor, data, logger, is_master);
            }
        } else {
            log_error!(logger, "Error al obtener los nodos conocidos para broadcast");
        }
    }

    /// Envía un comando a todos los channels de las réplicas si el nodo es master.
    /// Si no es master, no hace nada.
    pub fn broadcast_command(&mut self, command: &[u8]) {
        if !self.is_master() {
            return;
        }

        let logger = self.get_logger().clone();

        if let Ok(mut guard) = self.cluster_info.lock() {
            for replica in guard.get_mut_replicas().iter_mut() {
                if let Err(e) = replica.tx_command(command) {
                    log_error!(
                        logger,
                        "Error enviando comando a replica {}: {}",
                        replica.get_node_id(),
                        e
                    );
                } else {
                    log_info!(
                        logger,
                        "Comando enviado a replica {}",
                        replica.get_node_id()
                    );
                }
            }
        } else {
            log_error!(self.get_logger(), "No se pudo obtener el lock de replicas");
        }
    }

    pub fn connect_to_master(
        cluster_info: ClusterInfoReference,
        logger: Sender<Vec<u8>>,
        ip: Ipv4Addr,
        port: u16,
    ) -> Option<TcpStream> {
        let addr = format!("{}:{}", ip, port);
        log_info!(&logger, "Conectando al socket del master en {}", addr);

        let mut connected = false;
        let mut stream: Option<TcpStream> = None;
        while !connected {
            match TcpStream::connect((ip, port)) {
                Ok(value) => {
                    connected = true;
                    stream = Some(value);
                },
                Err(err) => {
                    log_error!(&logger, "Error al conectar al master: {}", err);
                    continue;
                }
            }
        }

        let mut stream = stream.unwrap(); // TODO: sacar unwrap() y manejar el error adecuadamente
        let bytes: Vec<u8>;

        if let Ok(cluster) = cluster_info.lock() {
            let message_data = cluster_bus::build_meet_message(cluster);
            bytes = message_data.serialize();
        } else {
            log_error!(
                &logger,
                "No se pudo obtener el lock de cluster_info para enviar MEET"
            );
            return None;
        }

        let msg = encrypt_message(&bytes).unwrap_or(bytes);
        if let Err(err) = stream.write_all(&msg) {
            log_error!(&logger, "Error enviando mensaje de meet al master: {}", err);
            return None;
        }
        log_info!(&logger, "Mensaje MEET enviado al master en {}", addr);

        let pong_message = match recv_pong(&mut stream, &logger) {
            Ok(msg) => msg,
            Err(err) => {
                log_error!(&logger, "Error recibiendo PONG del master: {}", err);
                return None;
            }
        };
        log_info!(&logger, "PONG recibido del master");

        let master_neighbor =
            match NeighborNode::from_header(&pong_message.header, &ip.to_string(), port, &stream) {
                Ok(neighbor) => neighbor,
                Err(err) => {
                    log_error!(
                        &logger,
                        "Error creando NeighborNode desde el header: {}",
                        err
                    );
                    return None;
                }
            };

        if let Ok(mut cluster) = cluster_info.lock() {
            cluster.set_master_id(pong_message.header.node_id);

            cluster.add_known_node(master_neighbor);

            cluster.set_assigned_hashslots(pong_message.header.assigned_hashslots);
        } else {
            log_error!(
                &logger,
                "No se pudo obtener el lock de cluster_info para agregar el master neighbor"
            );
            return None;
        }

        let stream_clone = match stream.try_clone() {
            Ok(clone) => clone,
            Err(err) => {
                log_error!(&logger, "Error al clonar el stream: {}", err);
                return None;
            }
        };

        launch_receive_thread(cluster_info, &logger, stream_clone);

        Some(stream)
    }

    pub fn connect_replicas(
        cluster_info: ClusterInfoReference,
        logger: Sender<Vec<u8>>,
        ip: Ipv4Addr,
        port: u16,
    ) {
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

        thread::spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        log_info!(&logger, "Nueva conexión de replica recibida");
                        let logger_clone = logger.clone();
                        let cluster_clone = cluster_info.clone();

                        let handle = thread::spawn(move || {
                            cluster_bus::handle_replicas(
                                &logger_clone.clone(),
                                stream,
                                cluster_clone,
                            );
                        });
                        log_info!(
                            &logger.clone(),
                            "Termino el handle de la conexion a la replica: {:?}",
                            handle.thread()
                        );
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

        let cluster_info_reference = node.cluster_info.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let logger_clone = logger.clone();
                let cluster_clone = cluster_info_reference.clone();

                if let Ok(value) = stream {
                    cluster_bus::handle_cluster_bus(value, logger_clone, cluster_clone);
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
        if write_node_hashmap_to_file(&self.hashslots, &self.json_file).is_err() {
            println!("Error writing to file");
        }
    }

    /// Carga desde un archivo la informacion de los Hashlots
    pub fn load_from_file(&mut self) {
        match read_from_file_to_node_hashmap(&self.json_file) {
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
        if let Ok(mut cluster) = self.get_cluster_info().lock() {
            cluster.get_mut_known_nodes().push(neighbor)
        }
    }

    pub fn execute_command(
        &mut self,
        command: String,
        args: Vec<String>,
        allow_write: bool,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() {
            return Err(CommandError::InvalidArrayStringValue);
        }

        if !READ_COMMANDS.contains(command.as_str()) && !self.is_master() && !allow_write {
            log_info!(
                self.get_logger(),
                "No se puede ejecutar el comando {} en un nodo replica",
                command
            );
            return Err(CommandError::InvalidCommand);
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
                for arg in &args {
                    self.is_in_hashlot(arg)?;
                }
                sunion(&mut self.hashslots, args)
            }
            "sinter" => {
                for arg in &args {
                    self.is_in_hashlot(arg)?;
                }
                sinter(&mut self.hashslots, args)
            }
            "scard" => {
                self.is_in_hashlot(&args[0])?;
                scard(&self.hashslots, args)
            }
            "sdiff" => {
                for arg in &args {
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
                for (i, arg) in args.iter().enumerate().take(args.len() - 1) {
                    if i % 2 == 0 {
                        self.is_in_hashlot(arg)?;
                    }
                }
                mset(&mut self.hashslots, args)
            }
            "mget" => {
                for arg in &args {
                    self.is_in_hashlot(arg)?;
                }
                mget(&self.hashslots, args)
            }
            "strlen" => {
                self.is_in_hashlot(&args[0])?;
                strlen(&self.hashslots, args)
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
        let slot_position = match Self::search_hashtag(key) {
            Some(hashtag) => State::<XMODEM>::calculate(hashtag.as_bytes()) & 16383,
            None => State::<XMODEM>::calculate(key.as_bytes()) & 16383,
        };
        match self.cluster_info.lock() {
            Ok(cluster_info) => match cluster_info.check_hashslots(slot_position) {
                true => Ok(()),
                false => Err(Self::moved(&cluster_info, slot_position)),
            },
            Err(_) => Err(CommandError::InvalidNodeClusterMessage),
        }
    }

    pub fn search_hashtag(key: &str) -> Option<String> {
        let mut key = key.to_owned();
        match key.find('{') {
            Some(open_bracket) => {
                let mut substr = key.split_off(open_bracket + 1);
                match substr.find('}') {
                    Some(close_bracket) => {
                        let _ = substr.split_off(close_bracket);
                        Some(substr)
                    }
                    None => None,
                }
            }
            None => None,
        }
    }

    pub fn moved(cluster_info: &MutexGuard<ClusterInfo>, slot_position: u16) -> CommandError {
        for neighbor in cluster_info.get_known_nodes().iter() {
            if neighbor.check_hashslots(slot_position)
                && neighbor.get_master_id() == Some(Uuid::from_u128(0))
            {
                return CommandError::MovedError(slot_position, neighbor.get_addr_for_moved());
            }
        }
        CommandError::InvalidNodeClusterMessage
    }
}
