use crate::{
    document::{self, Document}, 
    logs::{log_error, log_info, log_warning, logger::{self, Logger}},  
    utils::{ArcMutexDocumentsHashmap, ArcMutexRedisRouter, TYPE_CREATE}};
use std::{sync::{mpsc::Sender}};

pub fn handle_control_message(logger: Sender<Vec<u8>>, documents: ArcMutexDocumentsHashmap, router: ArcMutexRedisRouter, message: &str) {
    //Estructura esperada del mensaje: user|nombre documento
    println!("Mensaje de control recibido: {}", message);
    let parts = message.split('|').collect::<Vec<&str>>();
    
    match parts.get(0){
        Some(&TYPE_CREATE) => {
            handle_create_message(logger, documents, router, parts);
        },
        _ => {
            log_warning!(logger, "Tipo de mensaje de control no reconocido: {}", message);
        }
    }
}

fn handle_create_message(logger: Sender<Vec<u8>>, documents: ArcMutexDocumentsHashmap, router: ArcMutexRedisRouter, parts: Vec<&str>) {
    //FORMATO: create|<user>|<nombre_documento>
    if parts.len() == 3 {
        let user = parts[1];
        let doc_name = parts[2];

        let mut docs_locked = documents.lock().unwrap();
        let mut router_locked = router.lock().unwrap();
        log_info!(logger, "Suscribiendo al canal del documento: {}", doc_name);
        let _ = router_locked.subscribe_to_channel(doc_name); //TODO: aca habria que handlear el error de la suscripcion

        document::save_new_document(&mut *router_locked, &mut *docs_locked, doc_name, user)
            .unwrap_or_else(|e| println!("Error al guardar el nuevo documento: {}", e));
        println!("Documento '{}' creado por usuario '{}'", doc_name, user);

    } else {
        log_warning!(logger, "Mensaje de creación de documento mal formado: {}", parts.join("|"));
    }
}
