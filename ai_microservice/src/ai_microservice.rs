use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender},
    },
    thread,
    time::Instant,
};

use protocol::{parser::Parser, resp_value::RespValue};
use threadpool::ThreadPool;

//use crate::pubsub_handlers::control_channel_handler;
//use crate::pubsub_handlers::documents_channel_handler;
use crate::{
    ai_channel_handler,
    utils::{AI_CHANNEL_NAME, LOG_PUBSUB_FILE, ROUTER_LOG_FILE},
};
use microservice::{log_error, log_info, logs::logger::Logger};

use encrypted_connection::encryption::decrypt_message;
use microservice::redis_router::RedisRouter;

pub struct AIMicroservice {
    router: Arc<Mutex<RedisRouter>>,
    channels_receiver: Receiver<Vec<u8>>,
}

static ADDRESSES: &[&str] = &["172.28.0.10:6379", "172.28.0.13:6389", "172.28.0.16:6399"];

impl AIMicroservice {
    pub fn new() -> Result<AIMicroservice, String> {
        println!("Iniciando microservicio de IA...");
        let addresses: Vec<String> = ADDRESSES.iter().map(|s| s.to_string()).collect();
        let router_logger =
            Logger::new(ROUTER_LOG_FILE).ok_or("Error al crear el logger para el router")?;
        let (mut router, channels_receiver) =
            RedisRouter::new(addresses, true, router_logger.get_log_channel())?; // devuelve None si falla

        router
            .subscribe_to_channel_without_response(AI_CHANNEL_NAME)
            .map_err(|e| format!("Error al suscribirse al canal de control: {}", e))?;

        let pubsub_logger = Logger::new(LOG_PUBSUB_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let pubsub_logger_channel = pubsub_logger.get_log_channel(); //manso nombre

        let ms = AIMicroservice {
            router: Arc::new(Mutex::new(router)),
            channels_receiver,
        };

        ms.start_pubsub_thread(pubsub_logger_channel);

        Ok(ms)
    }

    pub fn start_pubsub_thread(&self, logger: Sender<Vec<u8>>) {
        let router = self.router.clone();
        let pool = ThreadPool::new(3); // el maximo gratuito son 3 consultas concurrentes

        let mut parser = Parser::new();
        log_info!(logger, "Iniciando thread de PUB/SUB");
        loop {
            log_info!(logger, "Esperando mensajes en el canal de control de IA...");

            let message_result = self.channels_receiver.recv();

            match message_result {
                Ok(data) => {
                    log_info!(logger, "Recibidos {} bytes: ", data.len());
                    let msg = decrypt_message(&data).unwrap_or_else(|_| data.to_vec());
                    let parsed_response = parser.parse(&msg);
                    match parsed_response {
                        Ok((resp_val, _)) => {
                            log_info!(logger, "Respuesta recibida: {:?}", resp_val);
                            match resp_val {
                                RespValue::Array(Some(items)) if items.len() >= 3 => {
                                    if let (
                                        RespValue::BulkString(Some(cmd)),
                                        RespValue::BulkString(Some(_channel)),
                                        RespValue::BulkString(Some(msg)),
                                    ) = (&items[0], &items[1], &items[2])
                                    {
                                        if cmd == "message" {
                                            // Aquí se maneja el mensaje recibido

                                            log_info!(
                                                logger,
                                                "[MENSAJE DE CANAL DE CONTROL] {}",
                                                msg
                                            );
                                            // Si es un mensaje de control, se maneja de forma especial
                                            let router_clone = router.clone();
                                            let logger_clone = logger.clone();
                                            let msg_clone = msg.clone();
                                            pool.execute(move || {
                                                let start = Instant::now();
                                                let tid = thread::current().id();
                                                println!(
                                                    "TASK START thread={:?} msg_len={} time={:?}",
                                                    tid,
                                                    msg_clone.len(),
                                                    start
                                                );

                                                ai_channel_handler::handle_ia_message(
                                                    logger_clone,
                                                    router_clone,
                                                    &msg_clone,
                                                );
                                                let dur = start.elapsed();
                                                println!(
                                                    "TASK END   thread={:?} dur={:?}",
                                                    tid, dur
                                                );
                                            });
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
    }
}
