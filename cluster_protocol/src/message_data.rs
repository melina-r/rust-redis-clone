use std::io::{self, Error, ErrorKind};

use crate::gossip_entry::GossipEntry;

#[derive(Debug, Clone, PartialEq)]
pub enum MessageData {
    Ping { gossip: Vec<GossipEntry> },
    Pong { gossip: Vec<GossipEntry> },
    Meet { gossip: Vec<GossipEntry> },
}

impl MessageData {

    pub fn new_ping(gossip: Vec<GossipEntry>) -> Self {
        MessageData::Ping { gossip }
    }
    
    pub fn new_pong(gossip: Vec<GossipEntry>) -> Self {
        MessageData::Pong { gossip }
    }
    
    pub fn new_meet(gossip: Vec<GossipEntry>) -> Self {
        MessageData::Meet { gossip }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        match self {
            MessageData::Ping { gossip } => {
                buf.push(1);
                for entry in gossip {
                    buf.extend_from_slice(&entry.serialize());
                }
            }
            MessageData::Pong { gossip } => {
                buf.push(2);
                for entry in gossip {
                    buf.extend_from_slice(&entry.serialize());
                }
            }
            MessageData::Meet { gossip } => {
                buf.push(3);
                for entry in gossip {
                    buf.extend_from_slice(&entry.serialize());
                }
            }
        }

        buf
    }

    pub fn from_bytes(buf: &[u8]) -> io::Result<MessageData> {
        println!("Entering from_bytes MessageData with buffer size: {}", buf.len());
        let kind = buf[0];
        let mut cursor = 1;
        let mut entries = Vec::new();

        println!("Message type: {}", kind);
        while cursor + GossipEntry::get_serialized_size() <= buf.len() {
            let slice = &buf[cursor..cursor + GossipEntry::get_serialized_size()];
            let entry = GossipEntry::from_bytes(slice)?;
            entries.push(entry);
            cursor += GossipEntry::get_serialized_size();
        };

        println!("Parsed {} entries", entries.len());
        match kind {
            1 => Ok(MessageData::Ping { gossip: entries }),
            2 => Ok(MessageData::Pong { gossip: entries }),
            3 => Ok(MessageData::Meet { gossip: entries }),
            _ => Err(Error::new(ErrorKind::InvalidData, "Unknown message type")),
        }
    }

}
