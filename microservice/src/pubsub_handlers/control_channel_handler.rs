use crate::{
    document::{self, Document}, 
    spreadsheet::{self, SpreadSheet},
    logs::{log_error, log_info, log_warning, logger::{self, Logger}},  
    utils::{ArcMutexDocumentsHashmap, ArcMutexSpreadSheetsHashmap, ArcMutexRedisRouter, TYPE_CREATE, DOC_EXTENSION, CSV_EXTENSION}};
use std::{sync::{mpsc::Sender}};

pub fn handle_control_message(logger: Sender<Vec<u8>>, documents: ArcMutexDocumentsHashmap, spread_sheets: ArcMutexSpreadSheetsHashmap, router: ArcMutexRedisRouter, message: &str) {
    //Estructura esperada del mensaje: user|nombre documento
    println!("Mensaje de control recibido: {}", message);
    let parts = message.split('|').collect::<Vec<&str>>();
    
    match parts.get(0){
        Some(&TYPE_CREATE) => {
            handle_create_message(logger, documents, spread_sheets, router, parts);
        },
        _ => {
            log_warning!(logger, "Tipo de mensaje de control no reconocido: {}", message);
        }
    }
}

fn handle_create_message(logger: Sender<Vec<u8>>, documents: ArcMutexDocumentsHashmap, spread_sheets: ArcMutexSpreadSheetsHashmap, router: ArcMutexRedisRouter, parts: Vec<&str>) {
    //FORMATO: create|<user>|<nombre_documento>
    if parts.len() == 3 {
        let user = parts[1];
        let doc_name = parts[2];
        let doc_extension = doc_name.split('.').last().unwrap_or("");
        
        let mut router_locked = router.lock().unwrap();
        log_info!(logger, "Suscribiendo al canal del documento: {}", doc_name);
        let _ = router_locked.subscribe_to_channel(doc_name); //TODO: aca habria que handlear el error de la suscripcion
        

        match doc_extension {
            DOC_EXTENSION=> {
                let mut docs_locked = documents.lock().unwrap();
                document::save_new_document(&mut *router_locked, &mut *docs_locked, doc_name, user)
                    .unwrap_or_else(|e| println!("Error al guardar el nuevo documento: {}", e));
                println!("Documento '{}' creado por usuario '{}'", doc_name, user);
                return
            },
            CSV_EXTENSION=> {
                let mut spread_sheets_locked = spread_sheets.lock().unwrap();
                spreadsheet::save_new_spreadsheet(&mut *router_locked, &mut *spread_sheets_locked, doc_name, user)
                    .unwrap_or_else(|e| println!("Error al guardar la nueva hoja de calculo: {}", e));
                println!("Hoja de calculo '{}' creada por usuario '{}'", doc_name, user);
                return
            },
            _ => {
                log_error!(logger, "Extensión de documento no soportada: {}", doc_extension);
                return;
            }
        }

    } else {
        log_warning!(logger, "Mensaje de creación de documento mal formado: {}", parts.join("|"));
    }
}
