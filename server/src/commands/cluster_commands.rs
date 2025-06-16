pub mod cluster {
    use crate::commands::errors::CommandError;
    use crate::logs::log_debug;
    use crate::logs::log_error;
    use crate::logs::log_info;
    use crate::node::cluster_bus;
    use crate::node::cluster_info::ClusterInfo;
    use crate::node::neighbor_node::NeighborNode;
    use crate::node::redis_node::Node;
    use cluster_protocol::Message;
    use cluster_protocol::message_data::MessageData;
    use protocol::serializer::Serializer;
    use std::io::Read;
    use std::io::Write;
    use std::net::TcpStream;
    use std::thread;
    use std::sync::MutexGuard;
    use std::sync::mpsc::Sender;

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
        let _ = stream.write_all(&bytes);
    }

    pub fn recv_pong(
        stream: &mut TcpStream,
        logger: &Sender<Vec<u8>>,
    ) -> Result<Message, CommandError> {
        let mut buffer = [0u8; 1024];
        let bytes = stream
            .read(&mut buffer)
            .map_err(|_| CommandError::NoValueAssociated)?;
        log_debug!(logger, "Bytes leídos para el pong del master: {}", bytes);

        match Message::from_bytes(&buffer[..bytes]) {
            Ok(msg) => Ok(msg),
            Err(e) => {
                let raw = String::from_utf8_lossy(&buffer[..bytes]);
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
        let neighbors = node.get_neighbors_reference();
        if let Ok(neighbors_vec) = neighbors.lock() {
            if neighbors_vec.iter().any(|n| n.get_addr() == format!("{}:{}", ip, port)) {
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

    fn launch_receive_thread(node: &mut Node, stream: TcpStream) {
        let neighbors = node.get_neighbors_reference();
        let logger = node.get_logger().clone();
        let cluster = node.get_cluster_info();
        thread::spawn(move || {
            log_info!(logger, "Hilo de recepción de mensajes iniciado");
            cluster_bus::handle_messages(stream, logger.clone(), neighbors.clone(), cluster.clone());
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

        log_debug!(logger, "Vamos a entrar a star_conection con {}:{}", ip, port);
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
            node.add_neighbor(neighbor);
            log_info!(logger, "Nodo vecino agregado: {}", pong_msg.header.node_id);

            log_debug!(logger, "Vamos a lanzar el hilo de recepción de mensajes");
            // Crear hilo para recibir mensajes
            launch_receive_thread(node, stream);

            // Retornar OK
            let serializer = Serializer::new();
            Ok(serializer.serialize_simple_string("OK"))
        } else {
            Err(CommandError::InvalidNodeClusterMessage)
        }
    }

    pub fn neighbors(node: &mut Node, mut _elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_neighbors_reference().lock() {
            Ok(vec) => {
                log_debug!(node.get_logger(), "Obteniendo vecinos del nodo");
                if vec.is_empty() {
                    log_debug!(node.get_logger(), "No hay vecinos registrados");
                    let serializer = Serializer::new();
                    return Ok(serializer.serialize_null_array_value());
                }
                let ids: Vec<String> = vec
                    .iter()
                    .map(|neighbor| {
                        format!(
                            "{} {} {}",
                            neighbor.get_addr(),
                            neighbor.get_id(),
                            neighbor.get_last_ping_received()
                        )
                    })
                    .collect();
                log_debug!(node.get_logger(), "Vecinos obtenidos: {:?}", ids);
                let serializer = Serializer::new();
                Ok(serializer.serialize_bulk_strings_array(&ids))
            }
            Err(_) => Err(CommandError::NoValueAssociated),
        }
    }

    pub fn replicas(node: &mut Node, mut _elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_replicas_reference().lock() {
            Ok(vec) => {
                log_debug!(node.get_logger(), "Obteniendo réplicas del nodo");
                if vec.is_empty() {
                    log_debug!(node.get_logger(), "No hay réplicas registradas");
                    return Ok(Vec::new());
                }
                let ids: Vec<String> = vec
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
