use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{Arc, Mutex, MutexGuard, mpsc::Sender},
    thread::{self, sleep},
    time,
};

use chrono::Utc;
use cluster_protocol::{
    Message,
    gossip_entry::GossipEntry,
    message_data::MessageData,
    node_header::NodeHeader,
};
use protocol::serializer::Serializer;
use uuid::Uuid;

use crate::{
    commands::{errors::CommandError}, logs::{log_debug, log_error, log_info, log_warning}, node::{
        cluster_info::{ClusterInfo, ClusterInfoReference, KnownNodesReference}, neighbor_node::NeighborNode, redis_node::Node, replica::Replica
    }
};

pub type ReplicasReference = Arc<Mutex<Vec<Replica>>>;

fn send_meet(stream: &mut TcpStream, cluster_info: MutexGuard<ClusterInfo>) {
    let message_data = build_meet_message(cluster_info);
    let bytes = message_data.serialize();
    let _ = stream.write_all(&bytes);
}

pub fn recv_pong(
    stream: &mut TcpStream,
    logger: &Sender<Vec<u8>>,
) -> Result<Message, CommandError> {
    let mut buffer = [0u8; 1024];
    let bytes = stream
        .read(&mut buffer)
        .map_err(|_| CommandError::NoValueAssociated)?;
    log_debug!(logger, "Bytes leídos para el pong del master: {}", bytes);

    match Message::from_bytes(&buffer[..bytes]) {
        Ok(msg) => Ok(msg),
        Err(e) => {
            let raw = String::from_utf8_lossy(&buffer[..bytes]);
            log_error!(
                logger,
                "Error parseando PONG: {} - Contenido crudo: {}",
                e,
                raw
            );
            Err(CommandError::InvalidNodeClusterMessage)
        }
    }
}

fn connect_to_node(
    ip: &str,
    port: u16,
    logger: &Sender<Vec<u8>>,
) -> Result<TcpStream, CommandError> {
    let addr = format!("{}:{}", ip, port);
    match TcpStream::connect(addr) {
        Ok(stream) => {
            log_info!(logger, "Conectando al nodo {}:{}", ip, port);
            Ok(stream)
        }
        Err(_) => Err(CommandError::InvalidAdress),
    }
}

fn start_conection(
    ip: &str,
    port: u16,
    neighbors: &KnownNodesReference,
    cluster: &ClusterInfoReference,
    logger: &Sender<Vec<u8>>,
) -> Result<TcpStream, CommandError> {
    let neighbors = neighbors.lock();
    if let Ok(neighbors_vec) = neighbors {
        if neighbors_vec.iter().any(|n| n.get_addr() == format!("{}:{}", ip, port)) {
            log_error!(logger, "Ya somos vecinos de {}:{}", ip, port);
            return Err(CommandError::InvalidCommand);
        }
    } else {
        log_error!(logger, "Error al obtener los vecinos");
        return Err(CommandError::InvalidCommand);
    }

    // Creamos una conexión TCP al nodo especificado
    let mut stream =
        connect_to_node(ip, port, logger).map_err(|_| CommandError::InvalidAdress)?;

    // Enviamos un mensaje MEET al nodo
    let cluster_ref = cluster;
    let cluster_info = cluster_ref
        .lock()
        .map_err(|_| CommandError::NoValueAssociated)?;

    
    send_meet(&mut stream, cluster_info);

    log_info!(logger, "Conexión establecida con el nodo {}:{}", ip, port);
    Ok(stream)
}

fn launch_receive_thread(stream: TcpStream, logger: Sender<Vec<u8>>, neighbors: KnownNodesReference, cluster: ClusterInfoReference) {
    thread::spawn(move || {
        log_info!(logger, "Hilo de recepción de mensajes iniciado");
        handle_messages(stream, logger.clone(), neighbors.clone(), cluster.clone());
    });
}

pub fn meet(ip: &str, port: u16, neighbors: KnownNodesReference, cluster: ClusterInfoReference, logger: &Sender<Vec<u8>>) -> Result<Vec<u8>, CommandError> {
    let logger = logger.clone();

    log_debug!(logger, "Intentando conectar con el nodo {}:{}", ip, port);
    // Iniciar conexión con el nodo
    let mut stream = start_conection(ip, port, &neighbors, &cluster, &logger)?;

    log_debug!(logger, "Vamos a esperar un PONG del nodo {}:{}", ip, port);
    // Esperamos un PONG del nodo
    let pong_msg = recv_pong(&mut stream, &logger)?;
    log_info!(logger, "Mensaje PONG recibido correctamente");

    // Validar que sea un PONG
    if let MessageData::Pong { .. } = pong_msg.data {
        // Crear y guardar el NeighborNode
        let neighbor = NeighborNode::from_header(&pong_msg.header, ip, port, &stream)
            .map_err(|e| {
                log_error!(logger, "Error creando NeighborNode: {}", e);
                CommandError::NoValueAssociated
            })?;
        
        log_debug!(logger, "agregando nodo vecino: {}", neighbor.get_addr());
        if let Ok(mut vec) = neighbors.lock() {
            vec.push(neighbor);
        } else {
            log_error!(logger, "Error al lockear known_nodes");
            return Err(CommandError::NoValueAssociated);
        }

        log_info!(logger, "Nodo vecino agregado: {}", pong_msg.header.node_id);

        log_debug!(logger, "Abriendo hilo de recepción de mensajes para el nodo {}:{}", ip, port);
        // Crear hilo para recibir mensajes
        launch_receive_thread(stream, logger, neighbors, cluster);

        // Retornar OK
        let serializer = Serializer::new();
        Ok(serializer.serialize_simple_string("OK"))
    } else {
        Err(CommandError::InvalidNodeClusterMessage)
    }
}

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

fn build_gossip_entry(clusterinfo: &MutexGuard<ClusterInfo>) -> Vec<GossipEntry> {
    let mut neighbors_data = Vec::new();

    let neighbors = clusterinfo.get_known_nodes();

    if let Ok(neighbors_guard) = neighbors.lock() {
        for neighbor in neighbors_guard.iter() {
            let gossip_entry = GossipEntry::new(
                neighbor.get_id(),
                neighbor.get_ip(),
                neighbor.get_port(),
                neighbor.get_last_ping_received(),
                neighbor.get_last_ping_received(),
            );
            neighbors_data.push(gossip_entry);
        }
    }

    neighbors_data
}

pub fn build_meet_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);
    let gossip_entry = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_meet(gossip_entry);

    Message { header, data }
}

pub fn build_pong_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    let gossip_entry = build_gossip_entry(&clusterinfo);
    
    let data = MessageData::new_pong(gossip_entry);

    Message { header, data }
}

pub fn build_ping_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    let gossip_entry = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_ping(gossip_entry);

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
    gossip: &Vec<GossipEntry>,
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

    let mut neighbors_ids = Vec::new();
    log_debug!(logger, "Agregando nodo vecino: {}", neighbor.get_addr());
    // Lo siguiente agrega la replica y le manda un pong
    if let Ok(mut vec) = neighbors.lock() {
        vec.push(neighbor);
        log_info!(logger, "Nodo agregado: {:?}", header.node_id);

        for n in vec.iter() {
            neighbors_ids.push(n.get_id());
        }
        // Acá deberíamos chequear si los hashslots del nodo son los mismos que los nuestros
        // Si son iguales y el nodo que envia tiene un config_epoch menor, entonces
        // lo agregamos como replica de este nodo.

    }
    //TODO: CHEQUEAR
    log_debug!(logger, "Vamos a enviar un PONG al nodo: {}:{}", header.ip, header.port);
    if let Ok(cluster_info) = cluster.lock() {
        let message_data = build_pong_message(cluster_info);
        let bytes = message_data.serialize();
        let _ = stream.write_all(&bytes);
    }

    log_debug!(logger, "Vamos a agregar a los nodos que no conocemos del gossip");
    for gossip_entry in gossip {
        if neighbors_ids.contains(&gossip_entry.node_id) {
            log_debug!(logger, "Nodo conocido: {}:{}, skippeamos el meet", gossip_entry.ip, gossip_entry.port);
            continue;
        }
        log_debug!(logger, "Enviando MEET a uno del gossip entry: {}:{}", gossip_entry.ip, gossip_entry.port);

        let _ = meet(&gossip_entry.ip.to_string(), gossip_entry.port, neighbors.clone(), cluster.clone(), logger);
    }

    Ok(())
}

/// Busca en la lista de nodos conocidos el nodo que envió el MEET mediante
/// su ID. Actualiza su último PING recibido y su config_epoch. Al finalizar
/// envía un PONG.  
fn handle_ping_message(
    header: &NodeHeader,
    gossip: &Vec<GossipEntry>,
    mut stream: &TcpStream,
    logger: &Sender<Vec<u8>>,
    neighbors: KnownNodesReference,
    cluster: ClusterInfoReference,
) {
    
    let mut neighbors_id = Vec::new();
    let mut neighbors_guard = match neighbors.lock() {
        Ok(guard) => {
            for neighbor in guard.iter() {
                neighbors_id.push(neighbor.get_id());
            }
            guard
        },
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
        // Acá deberíamos chequear si los hashslots del nodo son los mismos que los nuestros
        // Si son iguales y el nodo que envia tiene un config_epoch mayor, entonces
        // nos convertimos en replica de ese nodo.
    } else {
        log_error!(
            logger,
            "Error al obtener nodo conocido {:?}",
            header.node_id
        );
    }
    

    if let Ok(cluster_info) = cluster.lock() {
        let message_data = build_pong_message(cluster_info);
        let bytes = message_data.serialize();
        let _ = stream.write_all(&bytes);
    }

    for gossip_entry in gossip {
        if neighbors_id.contains(&gossip_entry.node_id) {
            log_debug!(logger, "Nodo conocido: {}:{}, skippeamos el meet", gossip_entry.ip, gossip_entry.port);
            continue;
        }

        log_debug!(logger, "Enviando MEET a uno del gossip entry: {}:{}", gossip_entry.ip, gossip_entry.port);
        let _ = meet(&gossip_entry.ip.to_string(), gossip_entry.port, neighbors.clone(), cluster.clone(), logger);
    }
}

/// Busca en la lista de nodos conocidos el nodo que envió el PONG mediante
/// su ID, actualiza su último PING recibido y su config_epoch.
fn handle_pong_message(
    header: &NodeHeader,
    gossip: &Vec<GossipEntry>,
    logger: &Sender<Vec<u8>>,
    neighbors: KnownNodesReference,
    cluster_info: &ClusterInfoReference
) {
    let mut neighbors_id = Vec::new();
    let mut neighbors_guard = match neighbors.lock() {
        Ok(guard) => {
            for neighbor in guard.iter() {
                neighbors_id.push(neighbor.get_id());
            }
            guard
        },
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
    
    for gossip_entry in gossip {
        if neighbors_id.contains(&gossip_entry.node_id) {
            log_debug!(logger, "Nodo conocido: {}:{}, skippeamos el meet", gossip_entry.ip, gossip_entry.port);
            continue;
        }
        log_debug!(logger, "Enviando MEET a uno del gossip entry: {}:{}", gossip_entry.ip, gossip_entry.port);
        let _ = meet(&gossip_entry.ip.to_string(), gossip_entry.port, neighbors.clone(), cluster_info.clone(), logger);
    }
}

fn match_message_data(
    message: &Message,
    neighbors: KnownNodesReference,
    stream: &TcpStream,
    cluster: ClusterInfoReference,
    logger: &Sender<Vec<u8>>,
) {
    match &message.data {
        MessageData::Meet { gossip } => {
            if handle_meet_message(
                &message.header,
                gossip,
                logger,
                stream,
                neighbors.clone(),
                cluster.clone()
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

        MessageData::Ping { gossip } => {
            handle_ping_message(
                &message.header,
                gossip,
                stream,
                logger,
                neighbors.clone(),
                cluster.clone(),
            );
        }

        MessageData::Pong { gossip } => {
            handle_pong_message(&message.header, gossip, logger, neighbors.clone(), &cluster);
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

fn start_failover_process() {
    /*
    1. Incrementar el currentEpoch
    2. Enviar un FAILOVER_AUTH_REQUEST a todos los master del cluster
    3. Esperar respuestas FAILOVER_AUTH_ACK con un timeout NODE_TIME_OUT * 2
        3.1 Si el currentEpoch del packet recibido es menor al propio no se debe tener en cuenta
    4. Cuando reciba el AUTH_ACK de ambos masters gana la elección -> self_promote_to_master()

    Si no gana la eleccion debe esperar NODE_TIME_OUT * 4 y volver a intentarlo
     */
}

fn self_promote_to_master() {
    /*
    Solo un master puede "servir" un mismo slot
    En el handle ping vamos a tener que chequear que si recibimos un ping de
    un nodo master y tiene los mismos slots asignados que tengo yo con un
    configEpoch mas grande significa que tenemos que convertirnos en su replica.
    Capaz para el pong también.
    Entonces si un nodo que era master se quiere volver a conectar va a encontrarse
    con otro master que tiene un configEpoch mayor y sirve los mismos slots, asi que
    se deberia agregar como replica de este master.

    1. Eliminar los datos de su antiguo master y configurarse como master
    2. Enviar un PING con toda la información actualizada

    */
}

fn handle_failover_auth_request() {
    /*
    El nodo debe tener un lastVoteEpoch

    1. Chequear que se cumpla:
        - lastVoteEpoch es menor que el currentEpoch del message
        - el master de la replica que envía el mensaje tiene le link_state en false (?) <- está caido
        - el currentEpoch del mensaje no debe ser menor que el del master que lo recibe
        1.1 Si alguna condición no se cumple retorna sin hacer nada
    2. Incrementar el currentEpoch
    3. Enviar un FAILOVER_AUTH_ACK
    */
}

fn mark_node_as_disconnected(
    neighbors: KnownNodesReference,
    addr: SocketAddr,
    logger: &Sender<Vec<u8>>,
    cluster: ClusterInfoReference,
) {
    match neighbors.lock() {
        Ok(mut neighbors_guard) => {
            let id;
            if let Some(n) = neighbors_guard
                .iter_mut()
                .find(|n| n.get_socket_addr() == addr)
            {
                n.set_link_state(false);
                id = n.get_id();
            } else {
                return;
            }

            if let Ok(cluster_info) = cluster.lock() {
                if cluster_info.get_master_id() == Some(id) {
                    log_info!(
                        &logger,
                        "Nodo maestro desconectado: {}. Iniciando proceso de promoción.",
                        id
                    );
                    // start_failover_process();
                } else {
                    log_info!(&logger, "Se desconectó el nodo en la dirección: {}", addr);
                }
            } else {
                log_error!(&logger, "No se pudo lockear cluster_info");
            }
        }
        Err(_) => {
            log_error!(&logger, "No se pudo lockear known_nodes");
        }
    }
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
    let addr = match stream.peer_addr() {
        Ok(addr) => addr,
        Err(err) => {
            log_error!(&logger, "Error obteniendo la dirección del peer: {}", err);
            return;
        }
    };

    let mut buf = [0u8; 1024];
    loop {
        match stream.read(&mut buf) {
            Ok(bytes_read) => {
                if bytes_read == 0 {
                    log_warning!(&logger, "Conexión vacía desde {}", addr);

                    // Tenemos que marcar el stream como cerrado y el nodo como desconectado
                    // En el caso de que el nodo que se desconectó es el master nuestro se
                    // debe iniciar el proceso de promocion.
                    // mark_node_as_disconnected(neighbors.clone(), addr, &logger, cluster.clone());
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
                        log_error!(
                            &logger,
                            "Error parseando mensaje de {}: {}",
                            addr,
                            e
                        );
                    }
                }
            }
            Err(e) => {
                log_error!(&logger, "Error leyendo del stream: {}", e);
            }
        }
    }
}

pub fn handle_replicas(
    logger: &Sender<Vec<u8>>,
    mut stream: TcpStream,
    replicas: ReplicasReference,
    clusterinfo: Arc<Mutex<ClusterInfo>>,
) {
    log_info!(logger, "Conexion aceptada para replica nueva");
    let mut buf = [0u8; 1024];
    loop {
        let cluster = clusterinfo.clone();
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

                            let cluster_guard = match cluster.lock() {
                                Ok(cluster_info) => cluster_info,
                                Err(_) => {
                                    log_error!(logger, "Error al lockear cluster_info");
                                    return;
                                }
                            };
                            let pong_message = build_pong_message(cluster_guard);
                            let bytes = pong_message.serialize();
                            if let Err(e) = stream.write_all(&bytes) {
                                log_error!(logger, "Error enviando PONG a replica: {}", e);
                            } else {
                                log_info!(logger, "PONG enviado a replica");
                            }
                        },
                        MessageData::Ping { gossip } => {
                            // no sé si las replicas manejan PING, pero si lo hacen
                            // deberíamos manejarlo aquí.
                            // handle_ping_message(
                            //     &message.header,
                            //     &gossip,
                            //     &stream,
                            //     &logger.clone(),
                            //     replicas.clone(),
                            //     clusterinfo.clone(),
                            // );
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
            println!("Enviando PING a los vecinos...");
            if let Ok(mut neighbors) = neighbor_reference.lock() {
                println!("Obtenido lock de neighbors");
                for neighbor in neighbors.iter_mut() {
                    if !neighbor.get_link_state() {
                        log_warning!(
                            &logger_reference,
                            "Nodo {} está desconectado, no se enviará PING",
                            neighbor.get_addr()
                        );

                        // Quizás se podría eliminar de neighbors si está desconectado
                        continue;
                    }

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

            println!("lock liberado");

            sleep(time::Duration::from_millis(30000));
        }
    });
}
