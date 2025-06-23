use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{mpsc::Sender, Arc, Mutex, MutexGuard},
    thread::{self, sleep},
    time::{self, Duration},
};

use chrono::Utc;
use cluster_protocol::{
    Message, gossip_entry::GossipEntry, message_data::MessageData, node_header::NodeHeader,
};
use protocol::serializer::Serializer;
use uuid::Uuid;

use crate::{
    commands::errors::CommandError,
    logs::{log_debug, log_error, log_info, log_warning},
    node::{
        cluster_info::{self, ClusterInfo, ClusterInfoReference}, master::{self, Master}, neighbor_node::NeighborNode, redis_node::Node, replica::Replica
    },
};

use rand::Rng;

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
    let mut buffer = [0u8; 2048];
    let bytes = stream
        .read(&mut buffer)
        .map_err(|_| CommandError::NoValueAssociated)?;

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
    cluster: &ClusterInfoReference,
    logger: &Sender<Vec<u8>>,
) -> Result<TcpStream, CommandError> {
    if let Ok(cluster_guard) = cluster.lock() {
        if cluster_guard
            .get_known_nodes()
            .iter()
            .any(|n| n.get_addr() == format!("{}:{}", ip, port))
        {
            log_error!(logger, "Ya somos vecinos de {}:{}", ip, port);
            return Err(CommandError::InvalidCommand);
        }
    } else {
        log_error!(logger, "Error al obtener los vecinos");
        return Err(CommandError::InvalidCommand);
    }

    // Creamos una conexión TCP al nodo especificado
    let mut stream = connect_to_node(ip, port, logger).map_err(|_| CommandError::InvalidAdress)?;

    // Enviamos un mensaje MEET al nodo
    let cluster_ref = cluster;
    let cluster_info = cluster_ref
        .lock()
        .map_err(|_| CommandError::NoValueAssociated)?;

    send_meet(&mut stream, cluster_info);

    log_info!(logger, "Conexión establecida con el nodo {}:{}", ip, port);
    Ok(stream)
}

fn launch_receive_thread(
    stream: TcpStream,
    logger: Sender<Vec<u8>>,
    cluster: ClusterInfoReference,
) {
    thread::spawn(move || {
        log_info!(logger, "Hilo de recepción de mensajes iniciado");
        handle_messages(stream, logger.clone(), cluster.clone());
    });
}

pub fn meet(
    ip: &str,
    port: u16,
    cluster: ClusterInfoReference,
    logger: &Sender<Vec<u8>>,
) -> Result<Vec<u8>, CommandError> {
    let logger = logger.clone();

    // Iniciar conexión con el nodo
    let mut stream = start_conection(ip, port, &cluster, &logger)?;

    // Esperamos un PONG del nodo
    let pong_msg = recv_pong(&mut stream, &logger)?;
    log_info!(
        logger,
        "Mensaje PONG recibido correctamente de {}:{}",
        ip,
        port
    );

    // Validar que sea un PONG
    if let MessageData::Pong { .. } = pong_msg.data {
        // Crear y guardar el NeighborNode
        let neighbor =
            NeighborNode::from_header(&pong_msg.header, ip, port, &stream).map_err(|e| {
                log_error!(logger, "Error creando NeighborNode: {}", e);
                CommandError::NoValueAssociated
            })?;

        if let Ok(mut cluster_guard) = cluster.lock() {
            cluster_guard.add_known_node(neighbor);
        } else {
            log_error!(logger, "Error al lockear known_nodes");
            return Err(CommandError::NoValueAssociated);
        }

        log_info!(logger, "Nodo vecino agregado: {}", pong_msg.header.node_id);

        // Crear hilo para recibir mensajes
        launch_receive_thread(stream, logger, cluster);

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
        clusterinfo.get_master_id(),
        clusterinfo.get_master_ip(),
        clusterinfo.get_master_port(),
    )
}

fn build_gossip_entry(clusterinfo: &MutexGuard<ClusterInfo>) -> Vec<GossipEntry> {
    let mut neighbors_data = Vec::new();

    let neighbors = clusterinfo.get_known_nodes();

    for neighbor in neighbors.iter() {
        let gossip_entry = GossipEntry::new(
            neighbor.get_id(),
            neighbor.get_ip(),
            neighbor.get_port(),
            neighbor.get_last_ping_sent(),
            neighbor.get_last_msg_received(),
            neighbor.get_link_state() as u8,
        );
        neighbors_data.push(gossip_entry);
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

pub fn build_failover_auth_request_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    let gossip_entry = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_failover_auth_request(gossip_entry);

    Message { header, data }
}

pub fn build_failover_auth_ack_message(clusterinfo: MutexGuard<ClusterInfo>) -> Message {
    let header = build_header(&clusterinfo);

    let gossip_entry = build_gossip_entry(&clusterinfo);

    let data = MessageData::new_failover_auth_ack(gossip_entry);

    Message { header, data }
}

pub fn handle_cluster_bus(
    stream: TcpStream,
    logger: Sender<Vec<u8>>,
    cluster: ClusterInfoReference,
) {
    thread::spawn(move || {
        log_info!(&logger, "Conexion aceptada");
        let cluster_reference: Arc<Mutex<ClusterInfo>> = cluster.clone();
        let logger_clone = logger.clone();

        handle_messages(stream, logger_clone, cluster_reference);
    });
}

/// Crea un nuevo nodo vecino a partir del header del mensaje recibido.
/// Lo agrega a la lista de nodos conocidos y le envía un PONG al nodo
fn handle_meet_message(
    header: &NodeHeader,
    gossip: &Vec<GossipEntry>,
    logger: &Sender<Vec<u8>>,
    mut stream: &TcpStream,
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
    // Lo siguiente agrega la replica y le manda un pong
    if let Ok(mut cluster_guard) = cluster.lock() {
        cluster_guard.add_known_node(neighbor);
        log_info!(logger, "Nodo agregado: {:?}", header.node_id);

        for n in cluster_guard.get_known_nodes().iter() {
            neighbors_ids.push(n.get_id());
        }
        // Acá deberíamos chequear si los hashslots del nodo son los mismos que los nuestros
        // Si son iguales y el nodo que envia tiene un config_epoch menor, entonces
        // lo agregamos como replica de este nodo.
        neighbors_ids.push(cluster_guard.get_node_id());
        let message_data = build_pong_message(cluster_guard);
        let bytes = message_data.serialize();
        let _ = stream.write_all(&bytes);
    }

    if header.master_id != Some(Uuid::from_u128(0)) {
        return Ok(());
    }

    for gossip_entry in gossip {
        if neighbors_ids.contains(&gossip_entry.node_id) {
            continue;
        }

        log_debug!(
            logger,
            "Enviando MEET a uno del gossip entry: {}:{}",
            gossip_entry.ip,
            gossip_entry.port
        );

        let _ = meet(
            &gossip_entry.ip.to_string(),
            gossip_entry.port,
            cluster.clone(),
            logger,
        );
    }

    Ok(())
}

fn update_master(
    mut cluster: MutexGuard<ClusterInfo>,
    neighbor: &NeighborNode,
    logger: &Sender<Vec<u8>>,
) {
    // Si un nodo vecino tiene nuestros mismos slots asignados y un config_epoch mayor,
    // entonces debemos convertirnos en su replica.

    if cluster.get_master_id() != Some(neighbor.get_id())
     && cluster.get_assigned_hashslots() == neighbor.get_assigned_hashslots()
     && cluster.get_config_epoch() < neighbor.get_config_epoch()
    {
        log_info!(
            &logger,
            "Nodo vecino {:?} tiene un config_epoch mayor, convirtiéndonos en replica",
            neighbor.get_id()
        );

        cluster.set_master_id(neighbor.get_id());
        cluster.set_master_ip(neighbor.get_ip());
        cluster.set_master_port(neighbor.get_port());
    }
}

/// Busca en la lista de nodos conocidos el nodo que envió el MEET mediante
/// su ID. Actualiza su último PING recibido y su config_epoch. Al finalizar
/// envía un PONG.  
fn handle_ping_message(
    header: &NodeHeader,
    gossip: &Vec<GossipEntry>,
    mut stream: &TcpStream,
    logger: &Sender<Vec<u8>>,
    cluster: ClusterInfoReference,
) {
    let mut new_master = None;
    let mut self_ip = None;
    let mut self_port = None;
    let mut replication_started = false;
    match cluster.lock() {
        Ok(mut cluster_guard) => {
            if cluster_guard.get_master_id() != Some(header.node_id)
                && cluster_guard.get_assigned_hashslots() == header.assigned_hashslots
                && cluster_guard.get_config_epoch() < header.config_epoch
            {
                log_info!(
                    logger,
                    "Nodo vecino {:?} tiene un config_epoch mayor y nuestros mismos slots, convirtiéndonos en replica",
                    header.node_id
                );

                let mut new = Master::new(header.ip, header.port + 1000);
                new.set_id(header.node_id);

                new_master = Some(new);

                self_ip = Some(cluster_guard.get_ip());
                self_port = Some(cluster_guard.get_port());

                cluster_guard.set_master_id(header.node_id);
                cluster_guard.set_master_ip(header.ip);
                cluster_guard.set_master_port(header.port);
                replication_started = true;
            }
        }
        Err(_) => {
            log_error!(logger, "Error al lockear known_nodes para manejar el PING");
            return;
        }
    };

    if replication_started{
        let ip = match self_ip {
            Some(ip) => ip,
            None => {
                // log_error!(logger, "No se pudo obtener la IP del nodo");
                return;
            }
        };

        let port = match self_port {
            Some(port) => port,
            None => {
                log_error!(logger, "No se pudo obtener el puerto del nodo");
                return;
            }
        };

        let master = match new_master {
            Some(master) => master,
            None => {
                log_error!(logger, "No se pudo obtener el nodo maestro");
                return;
            }
        };

        master.start_replication(ip, port - 10000, cluster.clone(), logger.clone());

        let _ = meet(&header.ip.to_string(), header.port + 1000, cluster.clone(), &logger.clone());
        replication_started = false;
     }

    let mut neighbors_id = Vec::new();
    match cluster.lock() {
        Ok(mut guard) => {
            for neighbor in guard.get_mut_known_nodes().iter_mut() {
                if neighbor.get_id() == header.node_id {
                    neighbor.update_from_header(header);

                    log_info!(
                        logger,
                        "PING actualizado para nodo: {:?}",
                        neighbor.get_id()
                    );
                }

                neighbors_id.push(neighbor.get_id());
            }
            neighbors_id.push(guard.get_node_id());

            let message_data = build_pong_message(guard);
            let bytes = message_data.serialize();
            let _ = stream.write_all(&bytes);
        }
        Err(_) => {
            log_error!(
                logger,
                "No se pudo lockear known_nodes para manejar el PING"
            );
            return;
        }
    };

    if header.master_id != Some(Uuid::from_u128(0)) {
        return;
    }

    for gossip_entry in gossip {
        if neighbors_id.contains(&gossip_entry.node_id) {
            remove_duplicate_masters(cluster.clone(), logger); // se revisa que no haya 2 master con los mismos slots, si los hay nos quedamos con el que tenga linkstate true
            continue;
        }

        log_debug!(
            logger,
            "Enviando MEET a uno del gossip entry: {}:{}",
            gossip_entry.ip,
            gossip_entry.port
        );
        let _ = meet(
            &gossip_entry.ip.to_string(),
            gossip_entry.port,
            cluster.clone(),
            logger,
        );
    }
}

/// Busca en la lista de nodos conocidos el nodo que envió el PONG mediante
/// su ID, actualiza su último PING recibido y su config_epoch.
fn handle_pong_message(
    header: &NodeHeader,
    gossip: &Vec<GossipEntry>,
    logger: &Sender<Vec<u8>>,
    cluster_info: &ClusterInfoReference,
) {
    let mut neighbors_id = Vec::new();
    match cluster_info.lock() {
        Ok(mut guard) => {
            for neighbor in guard.get_mut_known_nodes().iter_mut() {
                if neighbor.get_id() == header.node_id {
                    neighbor.update_from_header(header);

                    log_info!(logger, "PONG recibido de nodo: {:?}", neighbor.get_id());
                }

                neighbors_id.push(neighbor.get_id());
            }
            neighbors_id.push(guard.get_node_id())
        }
        Err(_) => {
            log_error!(logger, "No se pudo lockear known_nodes para manejar el PONG");
            return;
        }
    };

    if header.master_id != Some(Uuid::from_u128(0)) {
        return;
    }

    for gossip_entry in gossip {
        if neighbors_id.contains(&gossip_entry.node_id) {
            continue;
        }
        log_debug!(
            logger,
            "Enviando MEET a uno del gossip entry: {}:{}",
            gossip_entry.ip,
            gossip_entry.port
        );
        let _ = meet(
            &gossip_entry.ip.to_string(),
            gossip_entry.port,
            cluster_info.clone(),
            logger,
        );
    }
}

fn match_message_data(
    message: &Message,
    stream: &TcpStream,
    cluster: ClusterInfoReference,
    logger: &Sender<Vec<u8>>,
) {
    match &message.data {
        MessageData::Meet { gossip } => {
            if handle_meet_message(&message.header, gossip, logger, stream, cluster.clone())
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
            handle_ping_message(&message.header, gossip, stream, logger, cluster.clone());
        }

        MessageData::Pong { gossip } => {
            handle_pong_message(&message.header, gossip, logger, &cluster);
        }

        MessageData::FailoverAuthRequest { .. } => {
            log_info!(
                logger,
                "Recibido FAILOVER_AUTH_REQUEST de {:?}",
                message.header.node_id
            );
            handle_failover_auth_request(&cluster, &message.header, logger, stream);
        }

        MessageData::FailoverAuthAck { .. } => {
            log_info!(
                logger,
                "Recibido FAILOVER_AUTH_ACK de {:?}",
                message.header.node_id
            );
            handle_failover_auth_ack(&cluster, &message.header, logger);
        }
    };
}

/// Si llega un mensaje de un nodo conocido y es un MEET o si es un nodo
/// desconocido y es un PING o PONG, lo ignoramos porque probablemente
/// haya un error.
fn ignore_message(
    cluster: ClusterInfoReference,
    node_id: Uuid,
    message: &Message,
    logger: &Sender<Vec<u8>>,
) -> bool {
    let already_known = {
        if let Ok(vec) = cluster.lock() {
            vec.get_known_nodes().iter().any(|n| n.get_id() == node_id)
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

        _ => {
            // Si es otro tipo de mensaje, no lo ignoramos
            return false;
        }
    };

    false
}

fn start_failover_process(cluster: ClusterInfoReference, logger: &Sender<Vec<u8>>) {
    // FALTAN CHEQUEOS DE QUE OTRA REPLICA HAYA SIDO PROMOVIDA A MASTER
    let old_master_id = {
        if let Ok(guard) = cluster.lock() {
            guard.get_master_id()
        } else {
            log_error!(
                logger,
                "Error al lockear cluster_info para obtener master_id"
            );
            return;
        }
    };

    /*
    1. Incrementar el currentEpoch
    2. Enviar un FAILOVER_AUTH_REQUEST a todos los master del cluster
    3. Esperar respuestas FAILOVER_AUTH_ACK con un timeout NODE_TIME_OUT * 2
        3.1 Si el currentEpoch del packet recibido es menor al propio no se debe tener en cuenta
    4. Cuando reciba el AUTH_ACK de ambos masters gana la elección -> self_promote_to_master()

    Si no gana la eleccion debe esperar NODE_TIME_OUT * 4 y volver a intentarlo
     */
    const NODE_TIME_OUT: u64 = 2000; // 2 segundos
    const MIN_VOTES: u8 = 2; // Necesitamos al menos 2 votos para promovernos a master
    let msg: Message;
    let mut promote = false;

    if let Ok(mut guard) = cluster.lock() {
        let current_epoch = guard.get_config_epoch();
        guard.set_config_epoch(current_epoch + 1);
        log_info!(logger, "Aumentamos el config_epoch para iniciar la elección: {}", guard.get_config_epoch());
        msg = build_failover_auth_request_message(guard);
    } else {
        log_error!(
            logger,
            "Error al lockear cluster_info para iniciar el proceso de failover"
        );
        return;
    }

    log_info!(
        logger,
        "Esperamos un NODE_TIME_OUT para que todos los nodos se enteren que el master está caído."
    );

    let mut rng = rand::thread_rng();
    let sleep_rand: i32 = rng.gen_range(500..1000);
    sleep(Duration::from_millis(30000 + sleep_rand as u64)); // espero un pingpong completo mas un delay aleatorio para que no manden las dos replicas al mismo tiempo

    if let Ok(mut guard) = cluster.lock() {
        let epoch = guard.get_config_epoch();
        guard.set_failover_auth_epoch(epoch);
    } else {
        log_error!(
            logger,
            "Error al lockear cluster_info para setear failover_auth_epoch"
        );
        return;
    }

    log_info!(
        logger,
        "Enviando FAILOVER_AUTH_REQUEST a todos los nodos maestros"
    );
    if let Ok(mut guard) = cluster.lock() {
        let bytes = msg.serialize();
        for neighbor_node in guard.get_mut_known_nodes().iter_mut() {
            if !neighbor_node.get_link_state() {
                continue;
            }

            if neighbor_node.get_master_id().is_some()
                && neighbor_node.get_master_id() != Some(Uuid::from_u128(0))
            {
                continue;
            }

            neighbor_node
                .send_message(bytes.as_slice())
                .map_err(|e| {
                    log_error!(
                        logger,
                        "Error al enviar FAILOVER_AUTH_REQUEST a {}: {}",
                        neighbor_node.get_addr(),
                        e
                    );
                })
                .ok();
            log_info!(
                logger,
                "Enviado FAILOVER_AUTH_REQUEST a nodo vecino: {}",
                neighbor_node.get_addr()
            );
        }
    } else {
        log_error!(
            logger,
            "Error al lockear known_nodes para enviar FAILOVER_AUTH_REQUEST"
        );
        return;
    }

    log_info!(logger, "VOY A ESPERAR EL ACK o QUE PASE EL TIMEOUT");
    let start_time = std::time::Instant::now();

    loop {
        let actual_master = {
            if let Ok(guard) = cluster.lock() {
                guard.get_master_id()
            } else {
                log_error!(
                    logger,
                    "Error al lockear cluster_info para manejar FAILOVER_AUTH_ACK"
                );
                return;
            }
        };

        if old_master_id != actual_master {
            log_info!(
                logger,
                "El master ha cambiado, saliendo del bucle de espera"
            );
            return;
        }

        if start_time.elapsed() >= Duration::from_millis(NODE_TIME_OUT * 20) {
            // exagero esto para que espere mas tiempo y ver si asi funciona
            log_info!(
                logger,
                "Tiempo de espera excedido, saliendo del bucle de espera"
            );
            break;
        }

        if let Ok(guard) = cluster.lock() {
            if guard.get_failover_auth_count() >= MIN_VOTES {
                log_info!(
                    logger,
                    "Ganamos la elección, tenemos suficientes votos. Promoviendo a master."
                );
                promote = true;
                break;
            }
        } else {
            log_error!(
                logger,
                "Error al lockear cluster_info para manejar FAILOVER_AUTH_ACK"
            );
        }
    }

    if promote {
        log_info!(logger, "Promoviendo nodo a master");
        self_promote_to_master(cluster, &logger);
    } else {
        if let Ok(mut guard) = cluster.lock() {
            log_info!(
                logger,
                "No se logró promover el nodo a master, reiniciando failover_auth_count y failover_auth_epoch"
            );
            guard.reset_failover_auth_count();
        } else {
            log_error!(
                logger,
                "Error al lockear cluster_info para reiniciar failover_auth_count y failover_auth_epoch"
            );
        }
        log_info!(
            logger,
            "No se logró promover el nodo a master, esperando NODE_TIME_OUT * 4 para reintentar"
        );
        sleep(Duration::from_millis(NODE_TIME_OUT * 16)); // espero a que pase un pingpong completo
        start_failover_process(cluster, logger); // acá hay peligro de recursión infinita si no se maneja bien el estado del cluster
    }
}

fn self_promote_to_master(cluster: ClusterInfoReference, logger: &Sender<Vec<u8>>) {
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
    let ping_message: Message;
    log_info!(logger, "Promoviendo nodo a master");
    let mut old_master_id = None;
    let my_slots: (u16, u16);
    let mut my_id = Uuid::from_u128(0);
    let ip: Ipv4Addr;
    let port: u16;

    if let Ok(mut guard) = cluster.lock() {
        // Guardar info para remover master luego
        old_master_id = guard.get_master_id();
        my_slots = guard.get_assigned_hashslots();
        my_id = guard.get_node_id();

        ip = guard.get_ip();
        port = guard.get_port();

        guard.remove_master();
        let config_epoch = guard.get_config_epoch();
        guard.set_config_epoch(config_epoch + 1);
        ping_message = build_ping_message(guard);

        log_info!(logger, "Nodo promovido a master:");
    } else {
        log_error!(
            logger,
            "Error al lockear cluster_info para promover a master"
        );
        return;
    }

    // Remover antigua master de nodos conocidos si corresponde
    if let Some(master_id) = old_master_id {
        if master_id != Uuid::from_u128(0) {
            if let Ok(mut guard) = cluster.lock() {
                let nodes = guard.get_mut_known_nodes();
                let before = nodes.len();
                nodes.retain(|n| {
                    // Remover solo si es master, tiene los mismos slots y es el antiguo master
                    !(n.get_id() == master_id
                        && n.get_master_id() == Some(Uuid::from_u128(0))
                        && n.get_assigned_hashslots() == my_slots
                        && n.get_id() != my_id)
                });
                let after = nodes.len();
                if before != after {
                    log_info!(
                        logger,
                        "Antigua master removida de nodos conocidos tras promoción"
                    );
                }
            }
        }
    }

    // abrir stream y lanzar hilo para replicas
    Node::connect_replicas(cluster.clone(), logger.clone(), ip, port + 1000);

    log_info!(logger, "Enviando PING a todos los nodos conocidos");
    if let Ok(mut guard) = cluster.lock() {
        let bytes = ping_message.serialize();
        for neighbor_node in guard.get_mut_known_nodes().iter_mut() {
            log_debug!(
                logger,
                "Enviando PING a nodo vecino: {}",
                neighbor_node.get_addr()
            );
            let _ = neighbor_node.send_message(&bytes);
        }
    }
}

fn handle_failover_auth_request(
    cluster: &ClusterInfoReference,
    header: &NodeHeader,
    logger: &Sender<Vec<u8>>,
    mut stream: &TcpStream,
) {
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

    log_info!(
        logger,
        "Recibido FAILOVER_AUTH_REQUEST de {:?}",
        header.node_id
    );
    let mut accept_request = false;
    if let Ok(cluster_guard) = cluster.lock() {
        // Chequear que el lastVoteEpoch sea menor al currentEpoch del mensaje
        if cluster_guard.get_last_vote_epoch() >= header.config_epoch {
            log_debug!(
                logger,
                "lastVoteEpoch: {} es mayor o igual que el currentEpoch del mensaje {} ",
                cluster_guard.get_last_vote_epoch(),
                header.config_epoch
            );
        }

        if cluster_guard.get_config_epoch() > header.config_epoch {
            log_debug!(
                logger,
                "currentEpoch: {} del mensaje es mayor que el del nodo {}",
                cluster_guard.get_config_epoch(),
                header.config_epoch
            );
        }

        if cluster_guard.get_last_vote_epoch() < header.config_epoch
            && cluster_guard.get_config_epoch() <= header.config_epoch
        {
            log_debug!(
                logger,
                "Condiciones para FAILOVER_AUTH_REQUEST cumplidas, falta ver si el master está caído"
            );
            let master_fail = cluster_guard
                .get_known_nodes()
                .iter()
                .find(|n| Some(n.get_id()) == header.master_id);

            if let Some(old_master) = master_fail {
                if !old_master.get_link_state() {
                    log_info!(
                        logger,
                        "El nodo master está caído, procesando FAILOVER_AUTH_REQUEST"
                    );
                    accept_request = true;
                } else {
                    log_warning!(
                        logger,
                        "El nodo master no está caído, no se envía FAILOVER_AUTH_ACK"
                    );
                }
            } else {
                log_warning!(
                    logger,
                    "No se encontró el nodo master en known_nodes, no se envía FAILOVER_AUTH_ACK"
                );
            }
        } else {
            log_warning!(
                logger,
                "No se cumplen las condiciones para enviar FAILOVER_AUTH_ACK"
            );
        }
    } else {
        log_error!(
            logger,
            "Error al lockear cluster_info para manejar FAILOVER_AUTH_REQUEST"
        );
    }

    if accept_request {
        log_info!(logger, "Enviando FAILOVER_AUTH_ACK a {:?}", header.node_id);
        let bytes: Vec<u8>;
        match cluster.lock() {
            Ok(mut guard) => {
                guard.set_last_vote_epoch(header.config_epoch);
                log_info!(
                    logger,
                    "Actualizando last_vote_epoch a {}",
                    guard.get_last_vote_epoch()
                );
                let message = build_failover_auth_ack_message(guard);
                bytes = message.serialize();
            }
            Err(_) => {
                log_error!(
                    logger,
                    "Error al lockear cluster_info para enviar FAILOVER_AUTH_ACK"
                );
                return;
            }
        };

        if stream.write_all(&bytes).is_err() {
            log_error!(
                logger,
                "Error enviando FAILOVER_AUTH_ACK a {:?}",
                header.node_id
            );
        } else {
            log_info!(logger, "FAILOVER_AUTH_ACK enviado a {:?}", header.node_id);
        }
    }
}

fn handle_failover_auth_ack(
    cluster: &ClusterInfoReference,
    header: &NodeHeader,
    logger: &Sender<Vec<u8>>,
) {
    log_info!(logger, "Recibido FAILOVER_AUTH_ACK de {:?}", header.node_id);
    if let Ok(mut guard) = cluster.lock() {
        // este chequeo quizas es necesario pero me está complicando la lógica
        // if guard.get_failover_auth_epoch() == header.config_epoch {
        //     log_info!(logger, "Voto recibido de {:?}, incrementando failover_auth_count", header.node_id);
        //     guard.increment_failover_auth_count();
        //     log_debug!(logger, "Nuevo failover_auth_count: {}", guard.get_failover_auth_count());
        // } else {
        //     log_warning!(logger, "FAILOVER_AUTH_ACK de {:?} con epoch {} no coincide con el esperado {}", header.node_id, header.config_epoch, guard.get_failover_auth_epoch());
        // }
        log_info!(
            logger,
            "Voto recibido de {:?}, incrementando failover_auth_count",
            header.node_id
        );
        guard.increment_failover_auth_count();
    } else {
        log_error!(
            logger,
            "Error al lockear cluster_info para manejar FAILOVER_AUTH_ACK"
        );
    }
}

fn mark_node_as_disconnected(
    addr: SocketAddr,
    logger: &Sender<Vec<u8>>,
    cluster: ClusterInfoReference,
) {
    let mut master_failed = false;
    match cluster.lock() {
        Ok(mut cluster_info) => {
            let neighbors = cluster_info.get_mut_known_nodes();
            if let Some(n) = neighbors.iter_mut().find(|n| n.get_socket_addr() == addr) {
                n.set_link_state(false);
                if cluster_info.get_master_addr() == Some(addr.to_string()) {
                    log_info!(
                        &logger,
                        "El nodo master se ha desconectado, iniciando proceso de promoción"
                    );
                    master_failed = true;
                } else {
                    log_debug!(
                        &logger,
                        "El nodo desconectado NO es el master, no se inicia promoción"
                    );
                }
            }
        }
        Err(_) => {
            log_error!(&logger, "No se pudo lockear known_nodes");
        }
    }

    if master_failed {
        log_info!(&logger, "Iniciando proceso de failover");
        start_failover_process(cluster, logger);
    } 
}

/// Mantiene un loop infinito leyendo mensajes del stream de un nodo
/// en particular. Si el mensaje es un MEET, PING o PONG, lo maneja
/// de acuerdo a su tipo.
pub fn handle_messages(
    mut stream: TcpStream,
    logger: Sender<Vec<u8>>,
    cluster: ClusterInfoReference,
) {
    let addr = match stream.peer_addr() {
        Ok(addr) => addr,
        Err(err) => {
            log_error!(&logger, "Error obteniendo la dirección del peer: {}", err);
            return;
        }
    };

    let mut buf = [0u8; 2048];
    loop {
        match stream.read(&mut buf) {
            Ok(bytes_read) => {
                if bytes_read == 0 {
                    log_warning!(&logger, "Conexión vacía desde {}", addr);

                    // Tenemos que marcar el stream como cerrado y el nodo como desconectado
                    // En el caso de que el nodo que se desconectó es el master nuestro se
                    // debe iniciar el proceso de promocion.
                    log_debug!(
                        &logger,
                        "Leimos 0 bytes vamos a cerrar la conexión con {}",
                        addr
                    );
                    mark_node_as_disconnected(addr, &logger, cluster);
                    log_debug!(&logger, "SE CERRÓ EL NODO EN LA DIRECCIÓN {}", addr);
                    return;
                }

                match Message::from_bytes(&buf[..bytes_read]) {
                    Ok(message) => {
                        let node_id = message.header.node_id;

                        if ignore_message(cluster.clone(), node_id, &message, &logger) {
                            continue;
                        }

                        match_message_data(&message, &stream, cluster.clone(), &logger);
                    }
                    Err(e) => {
                        log_error!(&logger, "Error parseando mensaje de {}: {}", addr, e);
                    }
                }
            }
            Err(e) => {
                log_error!(&logger, "Error leyendo del stream: {}", e);
                mark_node_as_disconnected(addr, &logger, cluster);
                return;
            }
        }
    }
}

pub fn handle_replicas(
    logger: &Sender<Vec<u8>>,
    mut stream: TcpStream,
    clusterinfo: Arc<Mutex<ClusterInfo>>,
) {
    log_info!(logger, "Conexion aceptada para replica nueva");
    let mut buf = [0u8; 2048];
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
                                if let Ok(mut guard) = cluster.lock() {
                                    guard.add_replica(new_repl);
                                } else {
                                    log_error!(logger, "Error al lockear cluster_info");
                                    return;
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
                        }
                        MessageData::Ping { .. } => {
                            let cluster_guard = match cluster.lock() {
                                Ok(mut cluster_info) => {
                                    let known_nodes = cluster_info.get_mut_known_nodes();

                                    if !known_nodes
                                        .iter()
                                        .any(|n| n.get_id() == message.header.node_id)
                                    {
                                        let new_neighbor = NeighborNode::from_header(
                                            &message.header,
                                            &message.header.ip.to_string(),
                                            message.header.port,
                                            &stream,
                                        );
                                        if let Ok(neighbor) = new_neighbor {
                                            known_nodes.push(neighbor);
                                            log_info!(logger, "Replica agregada a NeighborNode");
                                        } else {
                                            log_error!(
                                                logger,
                                                "Error creando NeighborNode desde header"
                                            );
                                        }
                                    }
                                    cluster_info
                                }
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
                break;
            }
        }
    }
}

pub fn send_ping(node: &mut Node) {
    let cluster_ref = node.get_cluster_info();
    let logger_reference = node.get_logger().clone();

    thread::spawn(move || {
        loop {
            let mut bytes: Vec<u8> = Vec::new();
            if let Ok(cluster_guard) = cluster_ref.lock() {
                let message_data = build_ping_message(cluster_guard);
                bytes = message_data.serialize();
            }

            if let Ok(mut cluster_guard) = cluster_ref.lock() {
                for neighbor in cluster_guard.get_mut_known_nodes().iter_mut() {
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
                        neighbor.set_link_state(false);
                    } else {
                        log_info!(&logger_reference, "PING enviado a {}", neighbor.get_addr());
                    }

                    neighbor.set_last_ping_sent(Utc::now().timestamp_millis() as u64);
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

fn remove_duplicate_masters(cluster: ClusterInfoReference, logger: &Sender<Vec<u8>>) {
    use std::collections::HashMap;

    // Mapea slots a (índice, link_state) SOLO para masters
    let mut slots_to_master: HashMap<(u16, u16), (usize, bool)> = HashMap::new();
    if let Ok(mut guard) = cluster.lock() {
        let nodes = guard.get_mut_known_nodes();
        let mut indices_to_remove = Vec::new();

        for (idx, node) in nodes.iter().enumerate() {
            let slots = node.get_assigned_hashslots();
            let is_master = node.get_master_id() == Some(Uuid::from_u128(0));
            let link_state = node.get_link_state();

            if is_master {
                if let Some(&(existing_idx, existing_link_state)) = slots_to_master.get(&slots) {
                    // Si ya hay un master para estos slots
                    if link_state && !existing_link_state {
                        // Preferimos el actual (activo), marcamos el anterior para eliminar
                        indices_to_remove.push(existing_idx);
                        slots_to_master.insert(slots, (idx, link_state));
                        log_info!(
                            logger,
                            "Reemplazando master inactivo por uno activo para slots {:?}",
                            slots
                        );
                    } else if !link_state && existing_link_state {
                        // Preferimos el anterior (activo), marcamos el actual para eliminar
                        indices_to_remove.push(idx);
                        log_info!(logger, "Descartando master inactivo para slots {:?}", slots);
                    } else {
                        // Ambos activos o ambos inactivos, descartamos el actual
                        indices_to_remove.push(idx);
                        log_info!(
                            logger,
                            "Descartando master duplicado para slots {:?}",
                            slots
                        );
                    }
                } else {
                    slots_to_master.insert(slots, (idx, link_state));
                }
            }
            // Si no es master, no se elimina aunque tenga los mismos slots
        }

        // Eliminar duplicados en orden inverso para no invalidar los índices
        indices_to_remove.sort_unstable_by(|a, b| b.cmp(a));
        for idx in indices_to_remove {
            let removed = nodes.remove(idx);
            log_info!(
                logger,
                "Nodo master duplicado removido: {} para slots {:?}",
                removed.get_id(),
                removed.get_assigned_hashslots()
            );
        }
    } else {
        log_error!(
            logger,
            "No se pudo lockear known_nodes para eliminar masters duplicados"
        );
    }
}
