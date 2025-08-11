use std::{
    sync::{Arc, Mutex, mpsc::{Sender, Receiver}},
    thread,
};

use protocol::{parser::Parser, resp_value::RespValue};
use threadpool::ThreadPool;

//use crate::pubsub_handlers::control_channel_handler;
//use crate::pubsub_handlers::documents_channel_handler;
use crate::{ai_channel_handler, utils::{AI_CHANNEL_NAME, LOG_PUBSUB_FILE}};
use microservice::{log_error, log_info, logs::logger::Logger};

use microservice::redis_router::RedisRouter;
use encrypted_connection::encryption::decrypt_message;

pub struct AIMicroservice {
    router: Arc<Mutex<RedisRouter>>,
    channels_receiver: Arc<Mutex<Receiver<Vec<u8>>>>,
}


static ADDRESSES: &[&str] = &[
    "172.28.0.10:6379",
    "172.28.0.13:6389",
    "172.28.0.16:6399"
];


impl AIMicroservice {
    pub fn new() -> Result<AIMicroservice, String> {
        println!("Iniciando microservicio de IA...");
        let addresses: Vec<String> = ADDRESSES.iter().map(|s| s.to_string()).collect();
        let (mut router, channels_receiver) = RedisRouter::new(addresses, true)?; // devuelve None si falla
        
        let channels_receiver = Arc::new(Mutex::new(channels_receiver));

        router
            .subscribe_to_channel_without_response(AI_CHANNEL_NAME)
            .map_err(|e| format!("Error al suscribirse al canal de control: {}", e))?;

        let pubsub_logger = Logger::new(LOG_PUBSUB_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let pubsub_logger_channel = pubsub_logger.get_log_channel(); //manso nombre

        let ms = AIMicroservice {
            router: Arc::new(Mutex::new(router)),
            channels_receiver
        };

        ms.start_pubsub_thread(pubsub_logger_channel);

        Ok(ms)
    }

    pub fn start_pubsub_thread(&self, logger: Sender<Vec<u8>>) {
        let router = self.router.clone();
        let channels_receiver = self.channels_receiver.clone();
        let pool = ThreadPool::new(4);

        thread::spawn(move || {
            let mut parser = Parser::new();
            log_info!(logger, "Iniciando thread de PUB/SUB");
            loop {
                log_info!(logger, "Esperando mensajes en el canal de control de IA...");

                let receiver_guard = match channels_receiver.lock(){
                    Ok(guard) => guard,
                    Err(e) => {
                        log_error!(logger, "Error al bloquear el receptor de canales: {}", e);
                        continue;
                    }
                };

                let message_result = {
                    let receiver_guard = receiver_guard;
                    receiver_guard.recv()
                };

                match message_result {
                    Ok(data) => {
                        log_info!(logger, "Recibidos {} bytes: ", data.len());
                        let msg = decrypt_message(&data)
                                                    .unwrap_or_else(|_| data.to_vec());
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
                                                    ai_channel_handler::handle_ia_message(
                                                        logger_clone,
                                                        router_clone,
                                                        &msg_clone,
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
        });
   }
}
 