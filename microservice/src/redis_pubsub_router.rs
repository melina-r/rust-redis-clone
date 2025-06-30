use std::{collections::HashMap, io::Read, net::TcpStream, sync::mpsc::Receiver};

use client::client::Client;

use protocol::resp_value::RespValue;

use crate::{cluster_node::{self, ClusterNode}, redis_router_error::RedisRouterError};

pub struct RedisRouter {
    pub cluster_nodes: HashMap<String, ClusterNode>,
    cluster_ips: Vec<String>,
}