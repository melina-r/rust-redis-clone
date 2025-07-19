use protocol::resp_value::RespValue;

use crate::{
    document::{self},
    logs::{log_error, log_info, log_warning},
    spreadsheet::{self},
    utils::{
        ArcMutexFilesHashmap, ArcMutexRedisRouter, CSV_EXTENSION, DOC_EXTENSION, TYPE_CREATE,
        TYPE_LIST_DOCUMENTS, TYPE_USER_LOGIN, TYPE_USER_REGISTER,
    },
};
use std::sync::mpsc::Sender;

pub fn handle_control_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    message: &str,
) {
    //Estructura esperada del mensaje: user|nombre documento
    println!("Mensaje de control recibido: {}", message);
    let parts = message.split('|').collect::<Vec<&str>>();

    match parts.first() {
        Some(&TYPE_CREATE) => {
            handle_create_message(logger, files, router, parts);
        }
        Some(&TYPE_LIST_DOCUMENTS) => {
            handle_list_message(logger, files, router);
        }
        Some(&TYPE_USER_REGISTER) => {
            handle_register_user_message(logger, files, router, parts);
        }
        Some(&TYPE_USER_LOGIN) => {
            handle_login_user_message(logger, files, router, parts);
        }
        Some(&"user_registered") | Some(&"available_documents") => {}
        _ => {
            log_warning!(
                logger,
                "Tipo de mensaje de control no reconocido: {}",
                message
            );
        }
    }
}
