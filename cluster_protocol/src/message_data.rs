use std::io::{self, Error, ErrorKind};

use crate::gossip_entry::GossipEntry;

#[derive(Debug, Clone, PartialEq)]
pub enum MessageData {
    Ping { gossip: Vec<GossipEntry> },
    Pong { gossip: Vec<GossipEntry> },
    Meet { gossip: Vec<GossipEntry> },
    FailoverAuthRequest { gossip: Vec<GossipEntry> },
    FailoverAuthAck { gossip: Vec<GossipEntry> },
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

    pub fn new_failover_auth_request(gossip: Vec<GossipEntry>) -> Self {
        MessageData::FailoverAuthRequest { gossip }
    }

    pub fn new_failover_auth_ack(gossip: Vec<GossipEntry>) -> Self {
        MessageData::FailoverAuthAck { gossip }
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
            MessageData::FailoverAuthRequest { gossip } => {
                buf.push(4);
                for entry in gossip {
                    buf.extend_from_slice(&entry.serialize());
                }
            }
            MessageData::FailoverAuthAck { gossip } => {
                buf.push(5);
                for entry in gossip {
                    buf.extend_from_slice(&entry.serialize());
                }
            }
        }

        buf
    }

    pub fn from_bytes(buf: &[u8]) -> io::Result<MessageData> {
        let kind = buf[0];
        let mut cursor = 1;
        let mut entries = Vec::new();

        while cursor + GossipEntry::get_serialized_size() <= buf.len() {
            let slice = &buf[cursor..cursor + GossipEntry::get_serialized_size()];
            let entry = GossipEntry::from_bytes(slice)?;
            entries.push(entry);
            cursor += GossipEntry::get_serialized_size();
        }

        match kind {
            1 => Ok(MessageData::Ping { gossip: entries }),
            2 => Ok(MessageData::Pong { gossip: entries }),
            3 => Ok(MessageData::Meet { gossip: entries }),
            4 => Ok(MessageData::FailoverAuthRequest { gossip: entries }),
            5 => Ok(MessageData::FailoverAuthAck { gossip: entries }),
            _ => Err(Error::new(ErrorKind::InvalidData, "Unknown message type")),
        }
    }
}
