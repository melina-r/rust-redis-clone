use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex, MutexGuard, mpsc::Sender},
    thread::{self, sleep},
    time,
};

use chrono::Utc;
use cluster_protocol::{
    Message, gossip_entry::GossipEntry, message_data::MessageData, node_header::NodeHeader,
};
use uuid::Uuid;

use crate::{
    logs::{log_error, log_info, log_warning},
    node::{
        cluster_info::{ClusterInfo, ClusterInfoReference, KnownNodesReference},
        neighbor_node::NeighborNode,
        redis_node::Node,
        replica::Replica,
    },
};

pub type ReplicasReference = Arc<Mutex<Vec<Replica>>>;

fn build_header(clusterinfo: &MutexGuard<ClusterInfo>) -> NodeHeader {
    NodeHeader::new(
        clusterinfo.get_node_id(),
        clusterinfo.get_ip(),
        clusterinfo.get_port(),
        clusterinfo.get_config_epoch(),
        clusterinfo.get_assigned_hashslots(),
        1,
        clusterinfo.get_master_id(), // si usás u32 también
        clusterinfo.get_master_ip(),
        clusterinfo.get_master_port(),
    )
}

fn build_gossip_entry(clusterinfo: &MutexGuard<ClusterInfo>) -> GossipEntry {
    GossipEntry::new(
        clusterinfo.get_node_id(),
        clusterinfo.get_ip(),
        clusterinfo.get_port(),
        0, // last_ping
        0, // last_pong
    )
}

pub fn build_meet_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    // Podés mandarte vos mismo como gossip si querés testear
    let self_gossip = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_meet(vec![self_gossip]);

    Message { header, data }
}

pub fn build_pong_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    // Podés mandarte vos mismo como gossip si querés testear
    let self_gossip = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_pong(vec![self_gossip]);

    Message { header, data }
}

pub fn build_ping_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    // Podés mandarte vos mismo como gossip si querés testear
    let self_gossip = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_ping(vec![self_gossip]);

    Message { header, data }
}

pub fn handle_cluster_bus(
    stream: TcpStream,
    logger: Sender<Vec<u8>>,
    neighbors: KnownNodesReference,
    cluster: ClusterInfoReference,
) {
    thread::spawn(move || {
        log_info!(&logger, "Conexion aceptada");
        let neighbors_clone = neighbors.clone();
        let node_reference_clone: Arc<Mutex<ClusterInfo>> = cluster.clone();
        let logger_clone = logger.clone();

        handle_messages(stream, logger_clone, neighbors_clone, node_reference_clone);
    });
}

/// Crea un nuevo nodo vecino a partir del header del mensaje recibido.
/// Lo agrega a la lista de nodos conocidos y le envía un PONG al nodo
fn handle_meet_message(
    header: &NodeHeader,
    logger: &Sender<Vec<u8>>,
    mut stream: &TcpStream,
    neighbors: KnownNodesReference,
    cluster: ClusterInfoReference,
) -> Result<(), Box<dyn std::error::Error>> {
    let stream_neighbor = match stream.try_clone() {
        Ok(value) => value,
        Err(e) => {
            log_error!(logger, "Error al clonar el stream: {}", e);
            return Err(Box::new(e));
        }
    };

    let neighbor = NeighborNode::from_header(
        header,
        &header.ip.to_string(),
        header.port,
        &stream_neighbor,
    )?;

    // Lo siguiente agrega la replica y le manda un pong
    if let Ok(mut vec) = neighbors.lock() {
        vec.push(neighbor);
        log_info!(logger, "Nodo agregado: {:?}", header.node_id);

        if let Ok(cluster_info) = cluster.lock() {
            let message_data = build_pong_message(cluster_info);
            let bytes = message_data.serialize();
            let _ = stream.write_all(&bytes);
        }
    }

    Ok(())
}

/// Busca en la lista de nodos conocidos el nodo que envió el MEET mediante
/// su ID. Actualiza su último PING recibido y su config_epoch. Al finalizar
/// envía un PONG.  
fn handle_ping_message(
    header: &NodeHeader,
    mut stream: &TcpStream,
    logger: &Sender<Vec<u8>>,
    neighbors: KnownNodesReference,
    cluster: ClusterInfoReference,
) {
    let mut neighbors_guard = match neighbors.lock() {
        Ok(guard) => guard,
        Err(_) => {
            log_error!(
                logger,
                "No se pudo lockear known_nodes para manejar el PING"
            );
            return;
        }
    };

    if let Some(node_sender) = neighbors_guard
        .iter_mut()
        .find(|n| n.get_id() == header.node_id)
    {
        node_sender.set_last_ping_received(Utc::now().timestamp_millis() as u64);
        //node_sender.link_state = true;
        node_sender.set_config_epoch(header.config_epoch);

        log_info!(
            logger,
            "PING actualizado para nodo: {:?}",
            node_sender.get_id()
        );

        if let Ok(cluster_info) = cluster.lock() {
            let message_data = build_pong_message(cluster_info);
            let bytes = message_data.serialize();
            let _ = stream.write_all(&bytes);
        }
    } else {
        log_error!(
            logger,
            "Error al obtener nodo conocido {:?}",
            header.node_id
        );
    }
}

/// Busca en la lista de nodos conocidos el nodo que envió el PONG mediante
/// su ID, actualiza su último PING recibido y su config_epoch.
fn handle_pong_message(
    header: &NodeHeader,
    logger: &Sender<Vec<u8>>,
    neighbors: KnownNodesReference,
) {
    let mut neighbors_guard = match neighbors.lock() {
        Ok(guard) => guard,
        Err(_) => {
            let _ = logger.send(b"[ERR] No se pudo lockear known_nodes".to_vec());
            return;
        }
    };

    if let Some(node_sender) = neighbors_guard
        .iter_mut()
        .find(|n| n.get_id() == header.node_id)
    {
        node_sender.set_last_ping_received(Utc::now().timestamp_millis() as u64);
        //node_sender.link_state = true;
        node_sender.set_config_epoch(header.config_epoch);

        log_info!(logger, "PONG recibido de nodo: {:?}", node_sender.get_id());
    } else {
        log_error!(
            logger,
            "Error al obtener nodo conocido {:?}",
            header.node_id
        );
    }
}

fn match_message_data(
    message: &Message,
    neighbors: KnownNodesReference,
    stream: &TcpStream,
    cluster: ClusterInfoReference,
    logger: &Sender<Vec<u8>>,
) {
    match message.data {
        MessageData::Meet { .. } => {
            if handle_meet_message(
                &message.header,
                logger,
                stream,
                neighbors.clone(),
                cluster.clone(),
            )
            .is_err()
            {
                log_error!(
                    logger,
                    "Error al manejar el mensaje MEET de {:?}",
                    message.header.node_id
                );
            }
        }

        MessageData::Ping { .. } => {
            handle_ping_message(
                &message.header,
                stream,
                logger,
                neighbors.clone(),
                cluster.clone(),
            );
        }

        MessageData::Pong { .. } => {
            handle_pong_message(&message.header, logger, neighbors.clone());
        }
    };
}

/// Si llega un mensaje de un nodo conocido y es un MEET o si es un nodo
/// desconocido y es un PING o PONG, lo ignoramos porque probablemente
/// haya un error.
fn ignore_message(
    neighbors: KnownNodesReference,
    node_id: Uuid,
    message: &Message,
    logger: &Sender<Vec<u8>>,
) -> bool {
    let already_known = {
        if let Ok(vec) = neighbors.lock() {
            vec.iter().any(|n| n.get_id() == node_id)
        } else {
            false
        }
    };

    match message.data {
        MessageData::Meet { .. } => {
            if already_known {
                log_warning!(
                    logger,
                    "Llego un MEET de un nodo ya conocido: {:?}",
                    node_id
                );
                return true;
            }
        }

        MessageData::Ping { .. } | MessageData::Pong { .. } => {
            if !already_known {
                log_warning!(
                    logger,
                    "Llego un PING-PONG de un nodo desconocido: {:?}",
                    node_id
                );
                return true;
            }
        }
    };

    false
}

/// Mantiene un loop infinito leyendo mensajes del stream de un nodo
/// en particular. Si el mensaje es un MEET, PING o PONG, lo maneja
/// de acuerdo a su tipo.
pub fn handle_messages(
    mut stream: TcpStream,
    logger: Sender<Vec<u8>>,
    neighbors: KnownNodesReference,
    cluster: Arc<Mutex<ClusterInfo>>,
) {
    let mut buf = [0u8; 1024];
    loop {
        match stream.read(&mut buf) {
            Ok(bytes_read) => {
                if bytes_read == 0 {
                    let _ = logger.send(b"[WARN] Empty connection".to_vec());
                    return;
                }
                match Message::from_bytes(&buf[..bytes_read]) {
                    Ok(message) => {
                        let node_id = message.header.node_id;

                        if ignore_message(neighbors.clone(), node_id, &message, &logger) {
                            continue;
                        }

                        match_message_data(
                            &message,
                            neighbors.clone(),
                            &stream,
                            cluster.clone(),
                            &logger,
                        );
                    }
                    Err(e) => {
                        let log = format!("[ERR] Error parseando primer mensaje: {}", e);
                        let _ = logger.send(log.into_bytes());
                    }
                }
            }
            Err(e) => {
                let log = format!("[ERR] Error leyendo del stream: {}", e);
                let _ = logger.send(log.into_bytes());
            }
        }
    }
}

pub fn handle_replicas(
    logger: &Sender<Vec<u8>>,
    mut stream: TcpStream,
    replicas: ReplicasReference,
    clusterinfo: MutexGuard<ClusterInfo>,
) {
    log_info!(logger, "Conexion aceptada para replica nueva");
    let mut buf = [0u8; 1024];
    match stream.read(&mut buf) {
        Ok(bytes_read) => {
            if bytes_read == 0 {
                log_warning!(logger, "Empty connection");
                return;
            }

            match Message::from_bytes(&buf[..bytes_read]) {
                Ok(message) => match message.data {
                    MessageData::Meet { .. } => {
                        let new_replica = Replica::new(
                            &(message.header.ip.to_string()
                                + ":"
                                + &message.header.port.to_string()),
                            message.header.node_id,
                            logger.clone(),
                        );

                        if let Some(new_repl) = new_replica {
                            if let Ok(mut repl_vec) = replicas.lock() {
                                repl_vec.push(new_repl);
                            }

                            log_info!(
                                &logger,
                                "Nueva replica agregada: {}",
                                message.header.node_id
                            );
                        }

                        let pong_message = build_pong_message(clusterinfo);
                        let bytes = pong_message.serialize();
                        if let Err(e) = stream.write_all(&bytes) {
                            log_error!(logger, "Error enviando PONG a replica: {}", e);
                        } else {
                            log_info!(logger, "PONG enviado a replica");
                        }
                    }
                    _ => {
                        log_error!(&logger, "Mensaje recibido no es un MEET");
                    }
                },
                Err(e) => {
                    log_error!(&logger, "Error parseando mensaje de replica: {}", e);
                }
            }
        }
        Err(err) => {
            log_error!(&logger, "Error al leer del stream: {}", err);
        }
    }
}

pub fn send_ping(node: &mut Node) {
    let bytes: Vec<u8>;
    let cluster_ref = node.get_cluster_info();
    if let Ok(cluster_info) = cluster_ref.lock() {
        let message_data = build_ping_message(cluster_info);
        bytes = message_data.serialize();
    } else {
        log_error!(
            &node.get_logger(),
            "No se pudo obtener el lock de cluster_info para enviar PING"
        );
        return;
    };

    let neighbor_reference = node.get_neighbors_reference();
    let logger_reference = node.get_logger().clone();

    thread::spawn(move || {
        loop {
            if let Ok(mut neighbors) = neighbor_reference.lock() {
                for neighbor in neighbors.iter_mut() {
                    if let Err(err) = neighbor.send_message(&bytes) {
                        log_error!(
                            &logger_reference,
                            "Error enviando PING a {}: {}",
                            neighbor.get_addr(),
                            err
                        );
                    } else {
                        log_info!(&logger_reference, "PING enviado a {}", neighbor.get_addr());
                    }
                }
            } else {
                log_error!(
                    &logger_reference,
                    "No se pudo obtener el lock de known_nodes"
                );
            }

            sleep(time::Duration::from_millis(30000));
        }
    });
}
