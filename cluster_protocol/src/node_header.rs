use uuid::Uuid;
use std::{io::{self, Read}, net::{IpAddr, Ipv4Addr}};

#[derive(Debug, Clone, PartialEq)]
pub struct NodeHeader {
    pub node_id: Uuid,
    pub ip: Ipv4Addr,
    pub port: u16,
    pub config_epoch: u64,
    pub assigned_hashslots: (u16, u16),
    pub state: u8,
    pub master_id: Option<Uuid>,
    pub master_ip: Option<Ipv4Addr>,
    pub master_port: Option<u16>
}

impl NodeHeader {

    pub fn new(
        node_id: Uuid,
        ip: Ipv4Addr,
        port: u16,
        config_epoch: u64,
        assigned_hashslots: (u16, u16),
        state: u8,
        master_id: Option<Uuid>,
        master_ip: Option<Ipv4Addr>,
        master_port: Option<u16>,
    ) -> NodeHeader {
        NodeHeader {
            node_id,
            ip,
            port,
            config_epoch,
            assigned_hashslots,
            state,
            master_id,
            master_ip,
            master_port,
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut buf = Vec::new();
    
        // UUID (16 bytes)
        buf.extend_from_slice(self.node_id.as_bytes());
    
        // IP (4 bytes)
        buf.extend_from_slice(&self.ip.octets());
    
        // Puerto (2 bytes)
        buf.extend(&self.port.to_be_bytes());
    
        // Config epoch (8 bytes)
        buf.extend(&self.config_epoch.to_be_bytes());
    
        // Hashslots (2 x 2 bytes)
        buf.extend(&self.assigned_hashslots.0.to_be_bytes());
        buf.extend(&self.assigned_hashslots.1.to_be_bytes());
    
        // Estado (1 byte)
        buf.push(self.state);
    
        // Master ID (16 bytes si existe, sino 16 ceros)
        match self.master_id {
            Some(uuid) => buf.extend_from_slice(uuid.as_bytes()),
            None => buf.extend_from_slice(&[0u8; 16]),
        }

        match self.master_ip {
            Some(master) => buf.extend(&master.octets()),
            None => buf.extend(&[0u8; 4]),
        }
    
        // Master port (2 bytes si existe, sino 0)
        match self.master_port {
            Some(p) => buf.extend(&p.to_be_bytes()),
            None => buf.extend(&0u16.to_be_bytes()),
        }
    
        buf
    }

    pub fn get_serialized_size() -> usize {
        //Por las dudas
        16 + // UUID
        4 +  // IP
        2 +  // port
        8 +  // config_epoch
        2 + 2 + // assigned_hashslots
        1 +  // state
        16 + // master_id
        4 + // master ip
        2    // master_port
    }

    pub fn from_bytes(buf: &[u8]) -> io::Result<NodeHeader> {
        if buf.len() < Self::get_serialized_size() {
            println!("Buffer length: {} - Expected size: {} - FROM BYTES", buf.len(), Self::get_serialized_size());
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Incomplete buffer"));
        }

        let mut cursor = 0;

        println!("Vamos a leer el node_id");
        // UUID
        let node_id = Uuid::from_slice(&buf[cursor..cursor+16])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        cursor += 16;

        // IP
        let ip = Ipv4Addr::new(buf[cursor], buf[cursor+1], buf[cursor+2], buf[cursor+3]);
        cursor += 4;

        // Puerto
        let port = u16::from_be_bytes([buf[cursor], buf[cursor+1]]);
        cursor += 2;

        // Config epoch
        let config_epoch = u64::from_be_bytes(buf[cursor..cursor+8].try_into().unwrap());
        cursor += 8;

        // Hashslots
        let start = u16::from_be_bytes([buf[cursor], buf[cursor+1]]);
        cursor += 2;
        let end = u16::from_be_bytes([buf[cursor], buf[cursor+1]]);
        cursor += 2;

        // Estado
        let state = buf[cursor];
        cursor += 1;

        println!("Vamos a leer el master_id");
        // Master ID
        let master_id = Uuid::from_slice(&buf[cursor..cursor+16])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        println!("Vamos a leer el master_ip");
        // Master IP - a chequear si es asi
        let master_ip = Ipv4Addr::new(buf[cursor], buf[cursor+1], buf[cursor+2], buf[cursor+3]);
        cursor += 4;

        // Master port
        let master_port_raw = u16::from_be_bytes([buf[cursor], buf[cursor+1]]);
        let master_port = if master_port_raw == 0 { None } else { Some(master_port_raw) };


        Ok(NodeHeader {
            node_id,
            ip,
            port,
            config_epoch,
            assigned_hashslots: (start, end),
            state,
            master_id: Some(master_id),
            master_ip: Some(master_ip),
            master_port,
        })
    }

}
