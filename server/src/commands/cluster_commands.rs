pub mod cluster{

    use crate::node::redis_node::Node;
    use crate::node::neighbor_node::NeighborNode;
    use crate::commands::errors::CommandError;
    use std::io::Read;
    use std::io::Write;
    use std::net::IpAddr;
    use std::net::Ipv4Addr;
    use std::net::TcpStream;
    use chrono::Utc;
    use cluster_protocol::message_data::MessageData;
    use cluster_protocol::Message;
    use protocol::serializer::Serializer;

    pub fn meet(node: &mut Node, mut elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        
        let ip = elements.remove(0);
        let port_str = elements.remove(0);
        let port: u16 = port_str.parse().map_err(|_| CommandError::InvalidAdress)?;
        let addr = format!("{}:{}", ip, port);

        println!("ABRIENDO STREAM AL OTRO NODO en la direccion: {}:{}", ip, port);
        let mut stream = match TcpStream::connect(addr) {
            Ok(value) => {
                println!("Se creó el tcp stream para la direccion: {}", value.peer_addr().unwrap());
                value
            },
            Err(_) => {
                return Err(CommandError::InvalidAdress);
            }
        };
        println!("CONECTADO AL OTRO NODO?");

        let message_data = Node::build_meet_message(node.get_cluster_info().lock().unwrap());

        let bytes = message_data.serialize();
        let _ = stream.write_all(&bytes);
        println!("Se envió el mensaje de meet al otro nodo");
        
        let mut buffer = [0u8; 1024];
        let n = stream.read(&mut buffer).map_err(|_| CommandError::NoValueAssociated)?;
        let pong_msg = match Message::from_bytes(&buffer[..n]) {
            Ok(msg) => msg,
            Err(e) => {
                println!("errorxd");
                let raw = String::from_utf8_lossy(&buffer[..n]);
                eprintln!("[ERR] Error parseando PONG: {}\nContenido crudo: {}", e, raw);
                return Err(CommandError::InvalidNodeClusterMessage);
            }
        };
        println!("Se leyó algo");
        // 4. Validar que sea un PONG
        if let MessageData::Pong { .. } = pong_msg.data {
            let header = pong_msg.header;

            // 5. Crear y guardar el NeighborNode
            let ipv4_addr: Ipv4Addr = ip.parse().map_err(|_| CommandError::InvalidAdress)?;
            let neighbor = NeighborNode::new(
                header.node_id,
                IpAddr::V4(ipv4_addr),
                port,
                stream.try_clone().expect("falló try_clone"), //TODO: sacar el expect
                header.assigned_hashslots,
                Utc::now().timestamp_millis() as u64,
                Utc::now().timestamp_millis() as u64,
                header.config_epoch,
                header.master_id,
                header.master_ip,
                header.master_port
            );
            node.add_neighbor(neighbor);

            if let Some(master_ip) = node.get_master_ipv4() {
                if let Some(master_port) = node.get_master_port() {
                    if header.ip == master_ip && header.port == master_port {
                        node.set_master_id(header.node_id);
                    }
                }
            }

            let neighbors = node.get_neighbors_reference();
            let logger = node.get_logger().clone();
            let cluster = node.get_cluster_info();
            Node::handle_first_message(stream, logger.clone(), neighbors.clone(), cluster.clone());

            // 6. OK
            let serializer = Serializer::new();
            Ok(serializer.serialize_simple_string("OK"))
        } else {
            Err(CommandError::InvalidNodeClusterMessage)
        }



    }

    pub fn neighbors(node: &mut Node, mut _elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_neighbors_reference().lock() {
            Ok(vec) => {
                let ids: Vec<String> = vec.iter().map(|neighbor| format!("{} {} {}", neighbor.get_addr(), neighbor.get_id(), neighbor.get_last_ping_received())).collect();
                let serializer = Serializer::new();
                Ok(serializer.serialize_bulk_strings_array(&ids))
            },
            Err(_) => Err(CommandError::NoValueAssociated)
        }
    }

    pub fn replicas(node: &mut Node, mut _elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_replicas_reference().lock() {
            Ok(vec) => {
                let ids: Vec<String> = vec.iter().map(|repl| format!("{}", repl.get_node_id())).collect();
                let serializer = Serializer::new();
                Ok(serializer.serialize_bulk_strings_array(&ids))
            },
            Err(_) => Err(CommandError::NoValueAssociated)
        }
    }

}