pub mod cluster{

    use crate::node::redis_node::Node;
    use crate::node::redis_node::NeighborNode;
    use crate::commands::errors::CommandError;
    use std::net::TcpStream;
    use protocol::serializer::Serializer;

    pub fn meet(node: &mut Node, mut elements: Vec<String>) -> Result<Vec<u8>, CommandError> {
        
        let ip = elements.remove(0);
        let port = elements.remove(0);

        let stream = match TcpStream::connect(format!("{}:{}", ip, port)) {
            Ok(value) => value,
            Err(e) => {
                return Err(CommandError::InvalidAdress);
            }
        };

        let neighbor_node = NeighborNode::new(stream, (0, 0));

        node.add_neighbor(neighbor_node);
        let serializer = Serializer::new();
        Ok(serializer.serialize_simple_string("OK"))
    }


}