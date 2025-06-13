use std::{io::{self, Read}, net::Ipv4Addr};

use uuid::Uuid;

use crate::{message_data::MessageData, node_header::NodeHeader};

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub header: NodeHeader,
    pub data: MessageData
}


impl Message {

    pub fn serialize(&self) -> Vec<u8>{
        let mut buf = Vec::new();

        // Serializar el encabezado
        buf.extend_from_slice(&self.header.serialize());

        // Serializar el contenido del mensaje
        buf.extend_from_slice(&self.data.serialize());

        println!("Serialized message size: {}", buf.len());
        buf
    }

    pub fn from_bytes(buf: &[u8]) -> io::Result<Message> {
        println!("ENtering from_bytes message with buffer size: {}", buf.len());
        // Primero parseamos el header (tamaño fijo)
        let header_size = NodeHeader::get_serialized_size();

        if buf.len() < header_size {
            println!("buf len: {} - header_size: {}", buf.len(), header_size);
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Incomplete message"));
        }

        let header = NodeHeader::from_bytes(&buf[..header_size])?;

        // El resto del buffer es el MessageData
        let data = MessageData::from_bytes(&buf[header_size..])?;

        Ok(Message { header, data })
    }

}