use std::{
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use uuid::Uuid;

use crate::node::{master::Master, neighbor_node::NeighborNode, replica::Replica};

pub type ClusterInfoReference = Arc<Mutex<ClusterInfo>>;

pub struct ClusterInfo {
    node_id: Uuid,
    ip: Ipv4Addr,
    port: u16,
    config_epoch: u64,
    assigned_hashslots: (u16, u16),
    master: Option<Master>,
    known_nodes: Vec<NeighborNode>, 
    replicas: Vec<Replica>,
    last_ping: u64, //String,
    last_pong: u64, //String,
    last_vote_epoch: u64, 
    link_state: bool,
    failover_auth_count: u8,
    failover_auth_epoch: u64
}

impl ClusterInfo {
    pub fn new(
        node_id: Uuid,
        ip: Ipv4Addr,
        port: u16,
        config_epoch: u64,
        assigned_hashslots: (u16, u16),
        master: Option<Master>,
        known_nodes: Vec<NeighborNode>,
        replicas: Vec<Replica>,
        last_ping: u64,
        last_pong: u64,
        last_vote_epoch: u64,
        link_state: bool,
        failover_auth_count: u8,
        failover_auth_epoch: u64,
    ) -> Self {
        ClusterInfo {
            node_id,
            ip,
            port,
            config_epoch,
            assigned_hashslots,
            master,
            known_nodes,
            replicas,
            last_ping,
            last_pong,
            last_vote_epoch,
            link_state,
            failover_auth_count,
            failover_auth_epoch,
        }
    }

    // Getters
    pub fn get_node_id(&self) -> Uuid {
        self.node_id
    }

    pub fn get_self_id(&self) -> Uuid {
        self.node_id
    }

    pub fn get_ip(&self) -> Ipv4Addr {
        self.ip
    }

    pub fn get_port(&self) -> u16 {
        self.port
    }

    pub fn get_addr(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    pub fn get_config_epoch(&self) -> u64 {
        self.config_epoch
    }

    pub fn get_last_vote_epoch(&self) -> u64 {
        self.last_vote_epoch
    }

    pub fn get_assigned_hashslots(&self) -> (u16, u16) {
        self.assigned_hashslots
    }

    pub fn get_known_nodes(&self) -> &Vec<NeighborNode> {
        &self.known_nodes
    }

    pub fn get_mut_known_nodes(&mut self) -> &mut Vec<NeighborNode> {
        &mut self.known_nodes
    }

    pub fn get_replicas(&self) -> &Vec<Replica> {
        &self.replicas
    }

    pub fn get_mut_replicas(&mut self) -> &mut Vec<Replica> {
        &mut self.replicas
    }

    pub fn get_last_ping(&self) -> u64 {
        self.last_ping
    }

    pub fn get_last_pong(&self) -> u64 {
        self.last_pong
    }

    pub fn get_failover_auth_count(&self) -> u8 {
        self.failover_auth_count
    }

    pub fn get_failover_auth_epoch(&self) -> u64 {
        self.failover_auth_epoch
    }

    pub fn is_linked(&self) -> bool {
        self.link_state
    }

    pub fn get_master_id(&self) -> Option<Uuid> {
        self.master.as_ref().map(|master| master.get_id())
    }

    pub fn get_master_ip(&self) -> Option<Ipv4Addr> {
        self.master.as_ref().map(|master| master.get_ip())
    }

    pub fn get_master_port(&self) -> Option<u16> {
        self.master.as_ref().map(|master| master.get_port())
    }

    pub fn get_master_addr(&self) -> Option<String> {
        self.master.as_ref().map(|master| master.get_addr())
    }

    pub fn remove_master(&mut self) {
        self.master = None;
    }

    pub fn check_hashslots(&self, hashslot_position: u16) -> bool {
        hashslot_position >= self.assigned_hashslots.0
            && hashslot_position <= self.assigned_hashslots.1
    }

    // Setters
    pub fn set_config_epoch(&mut self, epoch: u64) {
        self.config_epoch = epoch;
    }

    pub fn set_failover_auth_epoch(&mut self, epoch: u64) {
        self.failover_auth_epoch = epoch;
    }

    pub fn reset_failover_auth_count(&mut self) {
        self.failover_auth_count = 0;
    }

    pub fn increment_failover_auth_count(&mut self) {
        self.failover_auth_count += 1;
    }

    pub fn set_last_vote_epoch(&mut self, epoch: u64) {
        self.last_vote_epoch = epoch;
    }

    pub fn set_assigned_hashslots(&mut self, assigned_hashslots: (u16, u16)) {
        self.assigned_hashslots = assigned_hashslots;
    }

    pub fn set_last_ping(&mut self, timestamp: u64) {
        self.last_ping = timestamp;
    }

    pub fn set_last_pong(&mut self, timestamp: u64) {
        self.last_pong = timestamp;
    }

    pub fn set_link_state(&mut self, state: bool) {
        self.link_state = state;
    }

    pub fn set_master_id(&mut self, master_id: Uuid) {
        if let Some(master) = &mut self.master {
            master.set_id(master_id);
        } else {
            let mut new_master = Master::new(Ipv4Addr::UNSPECIFIED, 0);
            new_master.set_id(master_id);
            self.master = Some(new_master);
        }
    }

    pub fn set_master_ip(&mut self, master_ip: Ipv4Addr) {
        if let Some(master) = &mut self.master {
            master.set_ip(master_ip);
        } else {
            self.master = Some(Master::new(master_ip, 0));
        }
    }

    pub fn set_master_port(&mut self, master_port: u16) {
        if let Some(master) = &mut self.master {
            master.set_port(master_port);
        } else {
            self.master = Some(Master::new(
                Ipv4Addr::UNSPECIFIED,
                master_port,
            ));
        }
    }

    pub fn set_master(&mut self, master: Master) {
        self.master = Some(master);
    }

    pub fn add_known_node(&mut self, node: NeighborNode) {
        if self.known_nodes.iter().any(|n| n.get_id() == node.get_id()) {
            return;
        }
        self.known_nodes.push(node);
    }

    pub fn remove_known_node(&mut self, node_id: Uuid) {
        self.known_nodes.retain(|n| n.get_id() != node_id);
    }

    pub fn add_replica(&mut self, replica: Replica) {
        if self.replicas.iter().any(|r| r.get_node_id() == replica.get_node_id()) {
            return;
        }
        self.replicas.push(replica);
    }
}
