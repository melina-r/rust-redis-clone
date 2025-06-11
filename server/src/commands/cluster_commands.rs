pub mod cluster{

    use crate::node::redis_node::Node;
    use crate::node::redis_node::NeighborNode;
    use crate::commands::errors::CommandError;
    use std::fmt::format;
    use std::io::Read;
    use std::io::Write;
    use std::net::TcpStream;
    use chrono::Utc;
    use cluster_protocol::message_data::MessageData;
    use cluster_protocol::Message;
    use protocol::serializer::Serializer;

    pub fn meet(node: &mut Node, mut elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        
        let ip = elements.remove(0);
        let port = elements.remove(0);
        let addr = format!("{}:{}", ip, port);

        println!("ABRIENDO STREAM AL OTRO NODO");
        let mut stream = match TcpStream::connect(addr) {
            Ok(value) => value,
            Err(e) => {
                return Err(CommandError::InvalidAdress);
            }
        };
        println!("CONECTADO AL OTRO NODO?");


        let message_data = Node::build_meet_message(node.get_cluster_info().lock().unwrap());

        let bytes = message_data.serialize();
        stream.write_all(&bytes);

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
            let neighbor = NeighborNode::new(
                header.node_id,
                stream.try_clone().expect("falló try_clone"), //TODO: sacar el expect
                header.assigned_hashslots,
                Utc::now().timestamp_millis() as u64,
                Utc::now().timestamp_millis() as u64,
                header.config_epoch,
            );
            node.add_neighbor(neighbor);

            // 6. OK
            let serializer = Serializer::new();
            Ok(serializer.serialize_simple_string("OK"))
        } else {
            return Err(CommandError::InvalidNodeClusterMessage)
        }

    }

    pub fn neighbors(node: &mut Node, mut elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        match node.get_neighbors_reference().lock() {
            Ok(vec) => {
                let ids: Vec<String> = vec.iter().map(|neighbor| format!("{} {} {}", neighbor.get_addr(), neighbor.get_id().to_string(), neighbor.get_last_ping_received())).collect();
                let serializer = Serializer::new();
                Ok(serializer.serialize_bulk_strings_array(&ids))
            },
            Err(_) => Err(CommandError::NoValueAssociated)
        }
    }


}