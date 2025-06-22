use crate::{
    spreadsheet::{self, SpreadSheet}, 
    logs::{log_error, log_info, log_warning, logger::{self, Logger}},
    utils::{ArcMutexSpreadSheetsHashmap, ArcMutexRedisRouter,TYPE_ACCEPT_JOIN, TYPE_JOIN, TYPE_UPDATE}};
use std::{sync::{mpsc::Sender}};

pub fn handle_spreadsheet_message(logger: Sender<Vec<u8>>,documents: ArcMutexSpreadSheetsHashmap, router: ArcMutexRedisRouter, channel: &str, message: &str) {
        log_info!(logger, "Mensaje de hoja de calculo recibido en canal {:?}: {}", channel, message);
        let parts = message.split('|').collect::<Vec<&str>>();
        

        match parts.get(0) {
            Some(&TYPE_JOIN) => {
                if parts.len() == 2 {
                    let user = parts[1];
                    handle_join_message(logger, documents, router, channel, user);
                } else {
                    log_warning!(logger, "Mensaje de join mal formado: {}", message);
                }
            },
            Some(&TYPE_UPDATE) => {
                handle_update_message(logger, documents, channel, parts);
            },
            _ => {
                log_warning!(logger, "Tipo de mensaje no reconocido: {}", message);
            }
        }    
    }

fn handle_update_message(logger: Sender<Vec<u8>>, spread_sheets: ArcMutexSpreadSheetsHashmap, document_name: &str, parts: Vec<&str>) {
    // FORMATO: update|<user>|<contenido>
    if parts.len() < 3 {
        log_warning!(logger, "Mensaje de actualización mal formado: {}", parts.join("|"));
        return;
    }

    let user = parts[1];
    let content = parts[2..].join("|");
    
    if let Some(spread_sheet) = spread_sheets.lock().unwrap().get_mut(document_name) {

        if (!spread_sheet.is_user_joined(user)) {
            log_warning!(logger, "El usuario '{}' no se encuentra entre los usuarios del documento '{}'", user, document_name);
            return;
        }
        let cell_and_diff = content[1..content.len() - 1].to_string();
        let vec = cell_and_diff.splitn(2, '|').collect::<Vec<&str>>();
        spread_sheet.update_cell_content(vec[0], vec[1]);
        log_info!(logger, "Contenido del documento '{}' actualizado: {}", document_name, content);
    } else {
        log_error!(logger, "No se encontró el documento '{}' para actualizar su contenido.", document_name);
    }
}

fn handle_join_message(logger: Sender<Vec<u8>>, documents: ArcMutexSpreadSheetsHashmap, router: ArcMutexRedisRouter, channel: &str, user: &str) {
    // FORMATO: join|<user>
    log_info!(logger, "Usuario '{}' quiere unirse al documento '{}'", user, channel);
    
    let mut router_locked = router.lock().unwrap();
    
    if let Some(document) = documents.lock().unwrap().get_mut(channel) {
        document.add_user(&user);
        let accept_join_message = build_accept_join_message(document);
        match router_locked.publish_to_channel(channel, &accept_join_message) {
            Ok(_) => {
                log_info!(logger, "Usuario '{}' agregado al documento '{}'", user, channel);
            },
            Err(e) => {
                log_error!(logger, "Error al agregar usuario al documento '{}': {}", channel, e);
            }
        }
    }   
}

fn build_accept_join_message(spread_sheet: &mut SpreadSheet) -> String {
    format!("{}|{}|{}", TYPE_ACCEPT_JOIN, spread_sheet.get_users_joined(), spread_sheet.get_serialized_content())
}