use crate::{
    gemini_api,
    utils::{TYPE_AI_DOCUMENT, TYPE_PROMPT},
};
use diff::diff::{escape, unescape};
use microservice::redis_router::RedisRouter;
use microservice::{log_error, log_warning};
use protocol::resp_value::RespValue;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub fn handle_ia_message(logger: Sender<Vec<u8>>, router: Arc<Mutex<RedisRouter>>, message: &str) {
    //Estructura esperada del mensaje: user|nombre documento
    println!("Mensaje de control recibido: {}", message);
    let parts = message.split('|').collect::<Vec<&str>>();

    match parts.first() {
        Some(&TYPE_PROMPT) => {
            handle_prompt_message(logger, router, parts);
        }
        Some(&TYPE_AI_DOCUMENT) => {
            handle_ai_document_message(logger, router, parts);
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

fn handle_prompt_message(
    logger: Sender<Vec<u8>>,
    router: Arc<Mutex<RedisRouter>>,
    parts: Vec<&str>,
) {
    // formato ai_prompt|user|documento|prompt
    if parts.len() == 5 {
        let _username = parts[1];
        let documento = parts[2];
        let position = parts[3];
        let prompt = parts[4];

        let prompt_with_size = prompt.to_owned() + " (Con maximo de 1024 caracteres) ";
        let ai_result = match gemini_api::request_gemini(&prompt_with_size) {
            Ok(result) => result,
            Err(_) => {
                log_error!(logger, "Error en la conexión con Gemini AI");
                return;
            }
        };
        let parsed_result = escape(&ai_result);
        let message = format!(
            "update|{}|INSERT:{}:{}",
            "ai_microservice", position, parsed_result
        );

        println!(
            "VAMOS A INTENTAR LOCKEAR EL ROUTER para {} ---------------------",
            prompt
        );
        let mut router_locked = match router.lock() {
            Ok(guard) => guard,
            Err(e) => {
                log_error!(logger, "Error al bloquear el router: {}", e);
                return;
            }
        };
        println!(
            "ROUTER BLOQUEADO para {} --------------------------------------",
            prompt
        );
        let _ = router_locked.publish_to_channel_without_response(documento, &message);
    }
}

fn handle_ai_document_message(
    logger: Sender<Vec<u8>>,
    router: Arc<Mutex<RedisRouter>>,
    parts: Vec<&str>,
) {
    // formato ai_document|user|documento|prompt
    if parts.len() == 4 {
        let _username = parts[1];
        let documento = parts[2];
        let prompt = parts[3];

        let message = format!("GET {{{}}}content", documento);
        let resp = match router.lock() {
            Ok(mut guard) => match guard.send_command_message(&message) {
                Ok(resp) => resp,
                Err(e) => {
                    log_error!(logger, "Error al enviar comando: {}", e);
                    return;
                }
            },
            Err(e) => {
                log_error!(logger, "Error al bloquear el router: {}", e);
                return;
            }
        };

        let content_with_prompt = if let RespValue::BulkString(Some(string)) = resp {
            "Prompt a usar:".to_string()
                + prompt
                + "(Responder unicamente modificando el texto que colocaré a continuación de la frase TEXTO A MODIFICAR) (No usar comillas dobles)"
                + "\nTEXTO A MODIFICAR: \n"
                + &unescape(&string)
        } else {
            return;
        };
        let ai_result = match gemini_api::request_gemini(&content_with_prompt) {
            Ok(result) => result,
            Err(_) => {
                log_error!(logger, "Error en la conexión con Gemini AI");
                return;
            }
        };
        let message = format!("replace_content|{}", escape(&ai_result));

        match router.lock() {
            Ok(mut guard) => {
                if let Err(e) = guard.publish_to_channel_without_response(documento, &message) {
                    log_error!(logger, "Error al publicar en el canal {}: {}", documento, e);
                }
            }
            Err(e) => {
                log_error!(logger, "Error al bloquear el router: {}", e);
            }
        }
    }
}
