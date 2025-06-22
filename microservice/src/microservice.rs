use std::{collections::{HashMap}, io::Read, sync::{mpsc::Sender, Arc, Mutex}, thread};

use protocol::{
    parser::Parser, resp_value::RespValue,
};

use crate::{document::{self, Document}, logs::{log_error, log_info, log_warning, logger::{self, Logger}}, pubsub_handlers::spreadsheet_channel_handler, redis_router::RedisRouter, spreadsheet::{self, SpreadSheet}, utils::{CSV_EXTENSION, DOC_EXTENSION}};
use crate::utils::{CONTROL_CHANNEL_NAME, LOG_PUBSUB_FILE, LOG_PERSISTENCE_FILE};
use crate::pubsub_handlers::control_channel_handler;
use crate::pubsub_handlers::documents_channel_handler;

type DocumentsHashmap = HashMap<String, Document>;
type SpreadSheetsHashmap = HashMap<String, SpreadSheet>;
type ArcMutexDocumentsHashmap = Arc<Mutex<DocumentsHashmap>>;
type ArcMutexSpreadSheetsHashmap = Arc<Mutex<SpreadSheetsHashmap>>;
type ArcMutexRedisRouter = Arc<Mutex<RedisRouter>>;
pub struct Microservice {
    router: ArcMutexRedisRouter,
    documents: ArcMutexDocumentsHashmap,
    spread_sheets: ArcMutexSpreadSheetsHashmap,
}

impl Microservice {

    pub fn new() -> Result<Microservice, String> {
        println!("Iniciando microservicio...");
        let mut router = RedisRouter::new()?; // devuelve None si falla

        let documents = HashMap::new();
        let spread_sheets = HashMap::new();

        router.subscribe_to_channel(CONTROL_CHANNEL_NAME)
            .map_err(|e| format!("Error al suscribirse al canal de control: {}", e))?;

        let pubsub_logger = Logger::new(LOG_PUBSUB_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let pubsub_logger_channel = pubsub_logger.get_log_channel(); //manso nombre

        let persistence_logger = Logger::new(LOG_PERSISTENCE_FILE)
            .ok_or("Error al crear el logger para thread de channels")?;
        let persistence_logger_channel = persistence_logger.get_log_channel();
        
        let ms = Microservice {
            router: Arc::new(Mutex::new(router)),
            documents: Arc::new(Mutex::new(documents)),
            spread_sheets: Arc::new(Mutex::new(spread_sheets)),
        };


        ms.start_pubsub_thread(pubsub_logger_channel);
        ms.start_persistence_thread(persistence_logger_channel);

        Ok(ms)
        
    }

    /* pub fn get_redis_documents(&mut self) -> Option<Vec<String>> {
        let message = format!("LRANGE {} 0 -1", DOCUMENTS_REDIS_KEY);
        let resp = self.router.send_command_message(&message).ok()?;

        match resp {
            RespValue::Array(Some(items)) => {
                let mut result = Vec::new();
                for item in items {
                    if let RespValue::BulkString(Some(bytes)) = item {
                        result.push(bytes);
                    } else {
                        println!("Item inesperado en array Redis");
                    }
                }
                Some(result)
            }
            RespValue::Error(s) => {
                println!("Redis Error: {}", s);
                None
            }
            _ => {
                println!("Redis devolvió un valor inesperado");
                None
            }
        }
    } */
    
    
    pub fn start_pubsub_thread(&self, logger: Sender<Vec<u8>>) {

        
        let documents = self.documents.clone();
        let spread_sheets = self.spread_sheets.clone();
        let router = self.router.clone();
        let mut stream_clone = {
            let mut router_guard = router.lock().unwrap();
            /* log_info!(logger, "Suscribiendo a canal de control");
            router_guard.subscribe_to_channel(CONTROL_CHANNEL_NAME)
                .expect("Error al suscribirse al canal de control"); */
            router_guard.get_channels_stream()
            /* .try_clone()
            .expect("falló el try_clone del TcpStream") */
        };
        
        thread::spawn(move || {
            let mut parser = Parser::new();
            log_info!(logger, "Iniciando thread de PUB/SUB");
            loop {
                log_info!(logger, "Esperando mensajes en el canal de control...");
                let mut data = [0; 1024];
                match stream_clone.read(&mut data) {
                    Ok(0) => {
                        log_info!(logger, "Conexión cerrada por el servidor.");
                        break;
                    }, // conexión cerrada
                    Ok(value) => {
                        log_info!(logger, "Recibidos {} bytes: ", value);
                        let parsed_response = parser.parse(&data[..value]);
                        match parsed_response {
                            Ok((resp_val, _)) => {
                                log_info!(logger, "Respuesta recibida: {:?}", resp_val);
                                match resp_val {
                                    RespValue::Array(Some(items)) if items.len() >= 3 => {
                                        if let (RespValue::BulkString(Some(cmd)), RespValue::BulkString(Some(channel)), RespValue::BulkString(Some(msg))) = (&items[0], &items[1], &items[2]) {
                                            if cmd == "message" {
                                                // Aquí se maneja el mensaje recibido
                                                let file_extension = channel.split('.').last().unwrap_or("");

                                                if channel == CONTROL_CHANNEL_NAME {
                                                    log_info!(logger, "[MENSAJE DE CANAL DE CONTROL] {}", msg);
                                                    // Si es un mensaje de control, se maneja de forma especial
                                                    control_channel_handler::handle_control_message(logger.clone(), documents.clone(), spread_sheets.clone(), router.clone(),&msg);
                                                } else if (file_extension == DOC_EXTENSION) {
                                                    // Si es un mensaje de documento, se actualiza el documento correspondiente
                                                    log_info!(logger, "[MENSAJE DE DOCUMENTO] Canal: {}, Contenido: {}", channel, msg);
                                                    documents_channel_handler::handle_documents_message(logger.clone(), documents.clone(), router.clone(), channel, &msg);
                                                } else if (file_extension == CSV_EXTENSION) {
                                                    // Si es un mensaje de hoja de cálculo, se actualiza la hoja de cálculo correspondiente
                                                    spreadsheet_channel_handler::handle_spreadsheet_message(logger.clone(), spread_sheets.clone(), router.clone(), channel, &msg);
                                                } else {
                                                    log_warning!(logger, "Tipo de mensaje no reconocido en canal '{}': {}", channel, msg);
                                                }
                                            }
                                        }
                                    }
                                    _ => log_error!(logger, "Respuesta inesperada: {:?}", resp_val),
                                }
    
                            },
                            Err(e) => log_error!(logger, "Error al parsear la respuesta: {:?}", e),
                        }
                    }
                    Err(e) => {
                        log_error!(logger, "Error al leer del socket: {:?} (details: {})", e, e);
                        // Puedes agregar lógica para reconectar aquí si es necesario
                        break;
                    }
                }
            }
        });
    }

    pub fn start_persistence_thread(&self, logger: Sender<Vec<u8>>) {
        // Aquí se puede implementar la lógica para persistir los documentos en Redis periódicamente
        // Por ejemplo, cada cierto tiempo o al recibir un mensaje de control específico
        let documents = self.documents.clone();
        let spread_sheets = self.spread_sheets.clone();
        let router = self.router.clone();
        log_info!(logger, "Iniciando hilo de persistencia de documentos...");
        thread::spawn(move || {
            loop {
                // Aquí se puede agregar la lógica para persistir los documentos
                // Por ejemplo, cada 10 segundos
                thread::sleep(std::time::Duration::from_secs(10));
                log_info!(logger, "Persistiendo documentos en Redis...");
                let docs_locked = documents.lock().unwrap();
                for doc_name in docs_locked.keys() {
                    let doc = docs_locked.get(doc_name).unwrap();
                    let mut router_locked = router.lock().unwrap();
                    if let Err(e) = document::update_document(&mut *router_locked, &doc) {
                        println!("Error al actualizar el documento {}: {}", doc_name, e);
                    } else {
                        println!("Documento '{}' persistido correctamente.", doc_name);
                    }
                }

                let spread_sheets_locked = spread_sheets.lock().unwrap();
                for sheet_name in spread_sheets_locked.keys() {
                    let sheet = spread_sheets_locked.get(sheet_name).unwrap();
                    let mut router_locked = router.lock().unwrap();
                    if let Err(e) = spreadsheet::save_state(&mut *router_locked, &sheet) {
                        println!("Error al actualizar la hoja de cálculo {}: {}", sheet_name, e);
                    } else {
                        println!("Hoja de cálculo '{}' persistida correctamente.", sheet_name);
                    }
                }
            }
        });
    }


}