use std::sync::mpsc::Sender;
use microservice::{log_error, log_warning};
use std::sync::{Arc, Mutex};
use microservice::redis_router::RedisRouter;
use crate::{gemini_api, utils::{TYPE_PROMPT, TYPE_AI_DOCUMENT}};
use protocol::resp_value::RespValue;

pub fn handle_ia_message(
    logger: Sender<Vec<u8>>,
    router: Arc<Mutex<RedisRouter>>,
    message: &str,
) {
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
){
    // formato ai_prompt|user|documento|prompt
    if parts.len() == 4 {
        let username = parts[1];
        let documento = parts[2];
        let prompt = parts[3];

        let mut router_locked = router.lock().unwrap();
        let prompt_with_size = prompt.to_owned() + " (Con maximo de 1024 caracteres) ";
        let ai_result = match gemini_api::request_gemini(&prompt_with_size){
            Ok(result) => result,
            Err(e) => {log_error!(logger, "Error en la conexión con Gemini AI");
                                    return},
        };
        let message= format!("ai_response|{}|{}", username, ai_result);

        let _ = router_locked.publish_to_channel_without_response(documento, &message);
    }
}

fn handle_ai_document_message(
    logger: Sender<Vec<u8>>,
    router: Arc<Mutex<RedisRouter>>,
    parts: Vec<&str>,
){
    // formato ai_document|user|documento|prompt
    if parts.len() == 4 {
        let username = parts[1];
        let documento = parts[2];
        let prompt = parts[3];

        let mut router_locked = router.lock().unwrap();

        let message = format!("GET {{{}}}content", documento);
        let resp = router_locked.send_command_message(&message).unwrap();
        let content_with_prompt = match resp{
            RespValue::BulkString(Some(string)) => string + prompt + "(Responder unicamente modificando el texto) (No usar comillas dobles)",
            _ => return,
        };
        let ai_result = match gemini_api::request_gemini(&content_with_prompt){
            Ok(result) => result,
            Err(e) => {log_error!(logger, "Error en la conexión con Gemini AI");
                                    return},
        };
        let message = format!("SET {{{}}}content  \"{}\"", documento, ai_result);

        let _resp = router_locked.send_command_message(&message).unwrap();

        //TODO ¿Avisar al usuario (o microservicio) del cambio en el contenido del documento?
    }
}