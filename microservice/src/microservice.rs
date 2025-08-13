use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender},
    },
    thread,
};

use protocol::{parser::Parser, resp_value::RespValue};

use crate::pubsub_handlers::control_channel_handler;
use crate::pubsub_handlers::documents_channel_handler;
use crate::utils::{CONTROL_CHANNEL_NAME, LOG_PERSISTENCE_FILE, LOG_PUBSUB_FILE, ROUTER_LOG};
use crate::{
    document::{self},
    logs::{log_error, log_info, logger::Logger},
    redis_router::RedisRouter,
    spreadsheet::{self},
    utils::ArcMutexFilesHashmap,
};
use encrypted_connection::encryption::decrypt_message;

type ArcMutexRedisRouter = Arc<Mutex<RedisRouter>>;
pub struct Microservice {
    router: ArcMutexRedisRouter,
    files: ArcMutexFilesHashmap,
    channels_receiver: Arc<Mutex<Receiver<Vec<u8>>>>,
}

static ADDRESSES: &[&str] = &["172.28.0.10:6379", "172.28.0.13:6389", "172.28.0.16:6399"];

impl Microservice {
    pub fn new() -> Result<Microservice, String> {
        println!("Iniciando microservicio...");
        let addresses: Vec<String> = ADDRESSES.iter().map(|s| s.to_string()).collect();

        let redis_logger =
            Logger::new(ROUTER_LOG).ok_or("Error al crear el logger para redis router")?;

        let (mut router, channels_receiver) =
            RedisRouter::new(addresses, true, redis_logger.get_log_channel())?; // devuelve None si falla

        let files = Arc::new(Mutex::new(HashMap::new()));
        let channels_receiver = Arc::new(Mutex::new(channels_receiver));

        let pubsub_logger = Logger::new(LOG_PUBSUB_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let pubsub_logger_channel = pubsub_logger.get_log_channel();

        {
            let mut files_locked = match files.lock() {
                Ok(guard) => guard,
                Err(_e) => {
                    return Err("Error al bloquear el hashmap de archivos".to_string());
                }
            };

            document::get_existing_files(&mut router, &mut files_locked)
                .map_err(|e| format!("Error al obtener archivos existentes: {}", e))?;

            spreadsheet::get_existing_files(&mut router, &mut files_locked)
                .map_err(|e| format!("Error al obtener hojas de cálculo existentes: {}", e))?;

            for file_name in files_locked.keys() {
                log_info!(
                    pubsub_logger_channel,
                    "Suscribiendo al canal: {}",
                    file_name
                );
                match router.subscribe_to_channel(file_name) {
                    Ok(resp) => {
                        log_info!(pubsub_logger_channel, "Respuesta de subscribe: {:?}", resp);
                    }
                    Err(e) => {
                        return Err(format!("Error al suscribirse al canal de control: {}", e));
                    }
                }
            }
        }

        router
            .subscribe_to_channel_without_response(CONTROL_CHANNEL_NAME)
            .map_err(|e| format!("Error al suscribirse al canal de control: {}", e))?;

        /* let pubsub_logger = Logger::new(LOG_PUBSUB_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let pubsub_logger_channel = pubsub_logger.get_log_channel(); */
 //manso nombre

        let persistence_logger = Logger::new(LOG_PERSISTENCE_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let persistence_logger_channel = persistence_logger.get_log_channel();

        let ms = Microservice {
            router: Arc::new(Mutex::new(router)),
            files,
            channels_receiver,
        };

        ms.start_pubsub_thread(pubsub_logger_channel);
        ms.start_persistence_thread(persistence_logger_channel);

        Ok(ms)
    }

    pub fn start_pubsub_thread(&self, logger: Sender<Vec<u8>>) {
        let files = self.files.clone();
        let router = self.router.clone();
        let channels_receiver = self.channels_receiver.clone();

        thread::spawn(move || {
            let mut parser = Parser::new();
            log_info!(logger, "Iniciando thread de PUB/SUB");
            loop {
                log_info!(logger, "Esperando mensajes en el canal de control...");

                let message_result = {
                    log_info!(logger, "lock receptor de canales start pubsub thread");
                    let receiver_guard = match channels_receiver.lock() {
                        Ok(guard) => guard,
                        Err(e) => {
                            log_error!(logger, "Error al bloquear el receptor de canales: {}", e);
                            continue;
                        }
                    };
                    log_info!(
                        logger,
                        "libero lock receptor de canales start pubsub thread"
                    );
                    receiver_guard.recv()
                };

                match message_result {
                    Ok(data) => {
                        let msg = decrypt_message(&data).unwrap_or_else(|_| data.to_vec());
                        let parsed_response = parser.parse(&msg);
                        match parsed_response {
                            Ok((resp_val, _)) => {
                                log_info!(logger, "Respuesta recibida: {:?}", resp_val);
                                match resp_val {
                                    RespValue::Array(Some(items)) if items.len() >= 3 => {
                                        if let (
                                            RespValue::BulkString(Some(cmd)),
                                            RespValue::BulkString(Some(channel)),
                                            RespValue::BulkString(Some(msg)),
                                        ) = (&items[0], &items[1], &items[2])
                                        {
                                            if cmd == "message" {
                                                // Aquí se maneja el mensaje recibido
                                                if channel == CONTROL_CHANNEL_NAME {
                                                    log_info!(
                                                        logger,
                                                        "[MENSAJE DE CANAL DE CONTROL] {}",
                                                        msg
                                                    );
                                                    // Si es un mensaje de control, se maneja de forma especial
                                                    control_channel_handler::handle_control_message(
                                                        logger.clone(),
                                                        files.clone(),
                                                        router.clone(),
                                                        msg,
                                                    );
                                                } else {
                                                    // Si es un mensaje de documento, se actualiza el documento correspondiente
                                                    log_info!(
                                                        logger,
                                                        "[MENSAJE DE DOCUMENTO] Canal: {}, Contenido: {}",
                                                        channel,
                                                        msg
                                                    );
                                                    documents_channel_handler::handle_documents_message(logger.clone(), files.clone(), router.clone(), channel, msg);
                                                }
                                            }
                                        }
                                    }
                                    _ => log_error!(logger, "Respuesta inesperada: {:?}", resp_val),
                                }
                            }
                            Err(e) => log_error!(logger, "Error al parsear la respuesta: {:?}", e),
                        }
                    }
                    Err(_) => {
                        log_error!(logger, "Error al recibir mensaje del canal");
                        break;
                    }
                }
            }
        });
    }

    pub fn start_persistence_thread(&self, logger: Sender<Vec<u8>>) {
        let files = self.files.clone();
        let router = self.router.clone();
        log_info!(logger, "Iniciando hilo de persistencia de documentos...");
        thread::spawn(move || {
            loop {
                thread::sleep(std::time::Duration::from_secs(5));
                log_info!(logger, "Persistiendo documentos en Redis...");

                let files_locked = match files.lock() {
                    Ok(guard) => guard,
                    Err(e) => {
                        log_error!(logger, "Error al bloquear el hashmap de archivos: {}", e);
                        continue;
                    }
                };

                for file_name in files_locked.keys() {
                    let file = match files_locked.get(file_name) {
                        Some(file) => file,
                        None => {
                            log_error!(logger, "Archivo no encontrado: {}", file_name);
                            continue;
                        }
                    };
                    let mut router_locked = match router.lock() {
                        Ok(guard) => guard,
                        Err(e) => {
                            log_error!(logger, "Error al bloquear el router: {}", e);
                            continue;
                        }
                    };
                    if let Err(e) = file.save_state(&mut router_locked) {
                        println!("Error al actualizar el archivo {}: {}", file_name, e);
                    } else {
                        println!("Archivo '{}' persistido correctamente.", file_name);
                    }
                }
            }
        });
    }
}
