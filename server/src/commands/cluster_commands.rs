pub mod cluster {
    use crate::commands::errors::CommandError;
    use crate::logs::log_debug;
    use crate::logs::log_error;
    use crate::logs::log_info;
    use crate::node::cluster_bus;
    use crate::node::cluster_info::ClusterInfo;
    use crate::node::cluster_info::ClusterInfoReference;
    use crate::node::neighbor_node::NeighborNode;
    use crate::node::redis_node::Node;
    use cluster_protocol::Message;
    use cluster_protocol::message_data::MessageData;
    use encrypted_connection::encryption::decrypt_message;
    use encrypted_connection::encryption::encrypt_message;
    use protocol::serializer::Serializer;
    use std::io::Read;
    use std::io::Write;
    use std::net::TcpStream;
    use std::sync::MutexGuard;
    use std::sync::mpsc::Sender;
    use std::thread;

    fn connect_to_node(
        ip: &str,
        port: u16,
        logger: &Sender<Vec<u8>>,
    ) -> Result<TcpStream, CommandError> {
        let addr = format!("{}:{}", ip, port);
        match TcpStream::connect(addr) {
            Ok(stream) => {
                log_info!(logger, "Conectando al nodo {}:{}", ip, port);
                Ok(stream)
            }
            Err(_) => Err(CommandError::InvalidAdress),
        }
    }

    fn send_meet(stream: &mut TcpStream, cluster_info: MutexGuard<ClusterInfo>) {
        let message_data = cluster_bus::build_meet_message(cluster_info);
        let bytes = message_data.serialize();
        let msg = encrypt_message(&bytes).unwrap_or_else(|_| {
            println!("Error al cifrar el mensaje MEET.");
            bytes
        });
        let _ = stream.write_all(&msg);
    }

    pub fn recv_pong(
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
    ) -> Result<Message, CommandError> {
        let mut buffer = [0u8; 2048];
        let bytes = stream
            .read(&mut buffer)
            .map_err(|_| CommandError::NoValueAssociated)?;
        log_debug!(logger, "Bytes leídos para el pong del master: {}", bytes);
        let msg = decrypt_message(&buffer[..bytes]).unwrap_or_else(|_| {
            log_error!(logger, "Error al descifrar el mensaje PONG");
            buffer[..bytes].to_vec()
        });

        match Message::from_bytes(&msg) {
            Ok(msg) => Ok(msg),
            Err(e) => {
                let raw = String::from_utf8_lossy(&msg);
                log_error!(
                    logger,
                    "Error parseando PONG: {} - Contenido crudo: {}",
                    e,
                    raw
                );
                Err(CommandError::InvalidNodeClusterMessage)
            }
        }
    }

    fn start_conection(
        ip: &str,
        port: u16,
        node: &mut Node,
        logger: &Sender<Vec<u8>>,
    ) -> Result<TcpStream, CommandError> {
        if let Ok(cluster) = node.get_cluster_info().lock() {
            if cluster
                .get_known_nodes()
                .iter()
                .any(|n| n.get_addr() == format!("{}:{}", ip, port))
            {
                log_error!(logger, "Ya somos vecinos de {}:{}", ip, port);
                return Err(CommandError::InvalidCommand);
            }
        } else {
            log_error!(logger, "Error al obtener los vecinos");
            return Err(CommandError::InvalidCommand);
        }

        // Creamos una conexión TCP al nodo especificado
        let mut stream =
            connect_to_node(ip, port, logger).map_err(|_| CommandError::InvalidAdress)?;

        // Enviamos un mensaje MEET al nodo
        let cluster_ref = node.get_cluster_info();
        let cluster_info = cluster_ref
            .lock()
            .map_err(|_| CommandError::NoValueAssociated)?;

        send_meet(&mut stream, cluster_info);

        log_info!(logger, "Conexión establecida con el nodo {}:{}", ip, port);
        Ok(stream)
    }

    pub fn launch_receive_thread(
        cluster_info: ClusterInfoReference,
        logger: &Sender<Vec<u8>>,
        stream: TcpStream,
    ) {
        let cluster_info = cluster_info.clone();
        let logger = logger.clone();
        thread::spawn(move || {
            log_info!(logger.clone(), "Hilo de recepción de mensajes iniciado");
            cluster_bus::handle_messages(stream, logger, cluster_info);
        });
    }

    pub fn meet(node: &mut Node, mut elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        if elements.len() < 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }

        let ip = elements.remove(0);
        let port_str = elements.remove(0);
        let port: u16 = port_str.parse().map_err(|_| CommandError::InvalidAdress)?;

        let logger = node.get_logger().clone();

        log_debug!(
            logger,
            "Vamos a entrar a star_conection con {}:{}",
            ip,
            port
        );
        // Iniciar conexión con el nodo
        let mut stream = start_conection(&ip, port, node, &logger)?;

        log_debug!(logger, "Vamos a esperar un PONG del nodo {}:{}", ip, port);
        // Esperamos un PONG del nodo
        let pong_msg = recv_pong(&mut stream, &logger)?;
        log_info!(logger, "Mensaje PONG recibido correctamente");

        // Validar que sea un PONG
        if let MessageData::Pong { .. } = pong_msg.data {
            // Crear y guardar el NeighborNode
            let neighbor = NeighborNode::from_header(&pong_msg.header, &ip, port, &stream)
                .map_err(|e| {
                    log_error!(logger, "Error creando NeighborNode: {}", e);
                    CommandError::NoValueAssociated
                })?;

            log_debug!(logger, "Vamos a agregar el vecino");
            let addr = neighbor.get_addr();
            node.add_neighbor(neighbor);
            log_info!(logger, "Nodo vecino agregado: {}", pong_msg.header.node_id);

            log_debug!(logger, "Vamos a lanzar el hilo de recepción de mensajes");
            // Crear hilo para recibir mensajes
            launch_receive_thread(node.get_cluster_info(), node.get_logger(), stream);
            println!(
                "Nodo {} agregado correctamente a travez de meet",
                addr
            );

            // Retornar OK
            let serializer = Serializer::new();
            Ok(serializer.serialize_simple_string("OK"))
        } else {
            Err(CommandError::InvalidNodeClusterMessage)
        }
    }

    pub fn neighbors(node: &mut Node, mut _elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_cluster_info().lock() {
            Ok(cluster) => {
                log_debug!(node.get_logger(), "Obteniendo vecinos del nodo");
                if cluster.get_known_nodes().is_empty() {
                    log_debug!(node.get_logger(), "No hay vecinos registrados");
                    let serializer = Serializer::new();
                    return Ok(serializer.serialize_null_array_value());
                }
                let ids: Vec<String> = cluster
                    .get_known_nodes()
                    .iter()
                    .map(|neighbor| neighbor.string())
                    .collect();
                log_debug!(node.get_logger(), "Vecinos obtenidos: {:?}", ids);
                println!("Vecinos obtenidos: {:?}", ids);
                let serializer = Serializer::new();
                Ok(serializer.serialize_bulk_strings_array(&ids))
            }
            Err(_) => Err(CommandError::NoValueAssociated),
        }
    }

    pub fn replicas(node: &mut Node, mut _elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_cluster_info().lock() {
            Ok(guard) => {
                log_debug!(node.get_logger(), "Obteniendo réplicas del nodo");
                if guard.get_replicas().is_empty() {
                    log_debug!(node.get_logger(), "No hay réplicas registradas");
                    return Ok(Vec::new());
                }
                let ids: Vec<String> = guard
                    .get_replicas()
                    .iter()
                    .map(|repl| format!("{}", repl.get_node_id()))
                    .collect();
                log_debug!(node.get_logger(), "Réplicas obtenidas: {:?}", ids);
                let serializer = Serializer::new();
                Ok(serializer.serialize_bulk_strings_array(&ids))
            }
            Err(_) => Err(CommandError::NoValueAssociated),
        }
    }
}
