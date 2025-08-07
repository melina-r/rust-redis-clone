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

fn handle_create_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    parts: Vec<&str>,
) {
    //FORMATO: create|<user>|<nombre_documento>
    if parts.len() == 3 {
        let user = parts[1];
        let doc_name = parts[2];
        let doc_extension = doc_name.split('.').next_back().unwrap_or("");

        let mut router_locked = match router.lock(){
            Ok(router_locked) => router_locked,
            Err(_) => return,
        };
        log_info!(logger, "Suscribiendo al canal del documento: {}", doc_name);
        let _ = router_locked.subscribe_to_channel_without_response(doc_name); //TODO: aca habria que handlear el error de la suscripcion

        let mut files_locked = match files.lock(){
            Ok(files_locked) => files_locked,
            Err(_) => return,
        };
        match doc_extension {
            DOC_EXTENSION => {
                document::save_new_document(&mut router_locked, &mut files_locked, doc_name, user)
                    .unwrap_or_else(|e| println!("Error al guardar el nuevo documento: {}", e));
                println!("Documento '{}' creado por usuario '{}'", doc_name, user);
                let docs_name = files_locked.keys().cloned().collect::<Vec<_>>().join("|");
                let message = format!("available_documents|{}", docs_name);
                let _ =
                    router_locked.publish_to_channel_without_response("control_channel", &message);
            }
            CSV_EXTENSION => {
                spreadsheet::save_new_file(&mut router_locked, &mut files_locked, doc_name, user)
                    .unwrap_or_else(|e| {
                        println!("Error al guardar la nueva hoja de calculo: {}", e)
                    });
                println!(
                    "Hoja de calculo '{}' creada por usuario '{}'",
                    doc_name, user
                );
                let docs_name = files_locked.keys().cloned().collect::<Vec<_>>().join("|");
                let message = format!("available_documents|{}", docs_name);
                let _ =
                    router_locked.publish_to_channel_without_response("control_channel", &message);
            }
            _ => {
                log_error!(
                    logger,
                    "Extensión de documento no soportada: {}",
                    doc_extension
                );
            }
        }
    } else {
        log_warning!(
            logger,
            "Mensaje de creación de documento mal formado: {}",
            parts.join("|")
        );
    }
}

fn handle_register_user_message(
    logger: Sender<Vec<u8>>,
    _files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    parts: Vec<&str>,
) {
    //FORMATO: register|username|password|nombre|mail
    if parts.len() == 5 {
        let username = parts[1];
        let password = parts[2];
        let nombre = parts[3];
        let mail = parts[4];

        let mut router_locked = match router.lock(){
            Ok(router_locked) => router_locked,
            Err(_) => return,
        };
        let message = format!("SISMEMBER {{usernames}} {}", username);
        let resp = router_locked.send_command_message(&message).unwrap_or(RespValue::Error("Error al enviar el comando".to_string()));
        match resp {
            RespValue::Integer(0) => {
                let mut message_add_user_data = String::from("MSET ");
                let password = format!("{{{}}}password {} ", username, password);
                message_add_user_data.push_str(&password);
                let nombre = format!("{{{}}}name \"{}\" ", username, nombre);
                message_add_user_data.push_str(&nombre);
                let apellido = format!("{{{}}}mail {}", username, mail);
                message_add_user_data.push_str(&apellido);
                let _ = router_locked.send_command_message(&message_add_user_data);
                let add_user_message = format!("SADD {{usernames}} {}", username);
                let _ = router_locked.send_command_message(&add_user_message);
            }
            _ => {
                log_warning!(logger, "Usuario {} ya existe!", username);
                return;
            }
        }
        let message = format!("user_registered|{}", username);
        let _ = router_locked.publish_to_channel_without_response("control_channel", &message);
        log_info!(logger, "Usuario creado con exito: {}", username);
    }
}

fn handle_login_user_message(
    logger: Sender<Vec<u8>>,
    _files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    parts: Vec<&str>,
) {
    //FORMATO: login|username|password
    if parts.len() == 3 {
        let username = parts[1];
        let password = parts[2];

        let mut router_locked = match router.lock(){
            Ok(router_locked) => router_locked,
            Err(_) => return,
        };
        let message = format!("SISMEMBER {{usernames}} {}", username);
        let resp = router_locked.send_command_message(&message).unwrap_or(RespValue::Error("Error al enviar el comando".to_string()));
        let message = match resp {
            RespValue::Integer(0) => format!("non_existent_user|{}", username),
            RespValue::Integer(1) => {
                let message = format!("GET {{{}}}password", username);
                let resp = router_locked.send_command_message(&message).unwrap_or(RespValue::Error("Error al enviar el comando".to_string()));
                match resp {
                    RespValue::BulkString(Some(val)) => {
                        if val == password {
                            log_info!(logger, "Login exitoso de usuario: {}", username);
                            format!("successful_login|{}", username)
                        } else {
                            format!("wrong_password|{}", username)
                        }
                    }

                    _ => return,
                }
            }
            _ => return,
        };
        let _ = router_locked.publish_to_channel_without_response("control_channel", &message);
    }
}

fn handle_list_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
) {
    let files_locked = match files.lock(){
            Ok(files_locked) => files_locked,
            Err(_) => return,
        };
    let docs_name = files_locked.keys().cloned().collect::<Vec<_>>().join("|");

    log_info!(logger, "Documentos presentes: {}", docs_name);

    let mut router_locked = match router.lock(){
            Ok(router_locked) => router_locked,
            Err(_) => return,
        };
    log_info!(logger, "Enviando los documentos activos.");

    let message = format!("available_documents|{}", docs_name);
    let _ = router_locked.publish_to_channel_without_response("control_channel", &message);
}
