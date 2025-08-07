use std::{
    io::{self, Error, ErrorKind},
    net::Ipv4Addr,
};

use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub struct GossipEntry {
    pub node_id: Uuid,
    pub ip: Ipv4Addr,
    pub port: u16,
    pub last_ping_sent: u64,
    pub last_ping_received: u64,
    pub link_state: u8,
}

impl GossipEntry {
    pub fn new(
        node_id: Uuid,
        ip: Ipv4Addr,
        port: u16,
        last_ping_sent: u64,
        last_ping_received: u64,
        link_state: u8,
    ) -> GossipEntry {
        GossipEntry {
            node_id,
            ip,
            port,
            last_ping_sent,
            last_ping_received,
            link_state,
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::get_serialized_size());

        buf.extend_from_slice(self.node_id.as_bytes());
        buf.extend_from_slice(&self.ip.octets());
        buf.extend_from_slice(&self.port.to_be_bytes());
        buf.extend_from_slice(&self.last_ping_sent.to_be_bytes());
        buf.extend_from_slice(&self.last_ping_received.to_be_bytes());
        buf.push(self.link_state);

        buf
    }

    pub fn get_serialized_size() -> usize {
        16 + // UUID
        4 +  // IP
        2 +  // Port
        8 +  // Last ping sent
        8 +  // Last ping received
        1 // Link state
    }

    pub fn from_bytes(buf: &[u8]) -> io::Result<Self> {
        if buf.len() < Self::get_serialized_size() {
            return Err(Error::new(
                ErrorKind::UnexpectedEof,
                "GossipEntry incompleto",
            ));
        }

        let mut cursor = 0;

        //node id
        let node_id = Uuid::from_slice(&buf[cursor..cursor + 16])
            .map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
        cursor += 16;

        //ip
        let ip = Ipv4Addr::new(
            buf[cursor],
            buf[cursor + 1],
            buf[cursor + 2],
            buf[cursor + 3],
        );
        cursor += 4;

        let port = u16::from_be_bytes([buf[cursor], buf[cursor + 1]]);
        cursor += 2;

        let last_ping_sent = u64::from_be_bytes(buf[cursor..cursor + 8].try_into().unwrap_or([0u8;8]));
        cursor += 8;

        let last_ping_received = u64::from_be_bytes(buf[cursor..cursor + 8].try_into().unwrap_or([0u8;8]));
        cursor += 8;

        let link_state = buf[cursor];
        // cursor += 1;

        Ok(GossipEntry {
            node_id,
            ip,
            port,
            last_ping_sent,
            last_ping_received,
            link_state,
        })
    }
}
