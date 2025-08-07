use crate::{
    file::File,
    logs::{log_error, log_info, log_warning},
    utils::{
        ArcMutexFilesHashmap, ArcMutexRedisRouter, TYPE_ACCEPT_JOIN, TYPE_EXIT, TYPE_JOIN,
        TYPE_UPDATE, TYPE_REPLACE_CONTENT
    },
};
use std::sync::mpsc::Sender;

pub fn handle_documents_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    channel: &str,
    message: &str,
) {
    log_info!(
        logger,
        "Mensaje de documento recibido en canal {:?}: {}",
        channel,
        message
    );
    let parts = message.split('|').collect::<Vec<&str>>();

    match parts.first() {
        Some(&TYPE_JOIN) => {
            if parts.len() == 2 {
                let user = parts[1];
                handle_join_message(logger, files, router, channel, user);
            } else {
                log_warning!(logger, "Mensaje de join mal formado: {}", message);
            }
        }
        Some(&TYPE_UPDATE) => {
            handle_update_message(logger, files, channel, parts);
        }
        Some(&TYPE_EXIT) => {
            if parts.len() == 2 {
                let user = parts[1];
                handle_exit_message(logger, files, router, channel, user);
            } else {
                log_warning!(logger, "Mensaje de exit mal formado: {}", message);
            }
        }
        Some(&TYPE_REPLACE_CONTENT) =>{
            if parts.len() == 2{
                let content = parts[1];
                handle_replace_content_message(logger, files, channel, content);
            }else{
                log_warning!(logger, "Mensaje de replace_content mal formado: {}", message);
            }
        }
        _ => {
            log_warning!(logger, "Tipo de mensaje no reconocido: {}", message);
        }
    }
}

fn handle_update_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    document_name: &str,
    parts: Vec<&str>,
) {
    // FORMATO: update|<user>|<contenido>
    if parts.len() < 3 {
        log_warning!(
            logger,
            "Mensaje de actualización mal formado: {}",
            parts.join("|")
        );
        return;
    }

    let user = parts[1];
    let content = parts[2..].join("|");

    if let Ok(mut result_file_lock) = files.lock() {
        if let Some(file) = result_file_lock.get_mut(document_name){
            if !file.is_user_joined(user) {
                log_warning!(
                    logger,
                    "El usuario '{}' no se encuentra entre los usuarios del documento '{}'",
                    user,
                    document_name
                );
                return;
            }

            file.update_content(&content);
            log_info!(
                logger,
                "Contenido del documento '{}' actualizado: {}",
                document_name,
                content
            );
    }} else {
        log_error!(
            logger,
            "No se encontró el documento '{}' para actualizar su contenido.",
            document_name
        );
    }
}

fn handle_replace_content_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    document_name: &str,
    content: &str,
){

    if let Ok(mut result_file_lock) = files.lock() {
        if let Some(file) = result_file_lock.get_mut(document_name){
        file.replace_content(&content);
        log_info!(
            logger,
            "Contenido del documento '{}' reemplazado: {}",
            document_name,
            content
        );
    }} else {
        log_error!(
            logger,
            "No se encontró el documento '{}' para actualizar su contenido.",
            document_name
        );
    }

}

fn handle_join_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    channel: &str,
    user: &str,
) {
    // FORMATO: join|<user>
    log_info!(
        logger,
        "Usuario '{}' quiere unirse al documento '{}'",
        user,
        channel
    );

    let mut router_locked = match router.lock(){
        Ok(router_locked) => router_locked,
        Err(_) => return,
    };

    let message = format!("SADD {{{}}}users {}", channel, user);
    let _ = router_locked.send_command_message(&message);

    if let Ok(mut result_file_lock) = files.lock() {
        if let Some(file) = result_file_lock.get_mut(channel) {
            file.add_user(user);
            let accept_join_message = build_accept_join_message(file.as_ref());
            match router_locked.publish_to_channel(channel, &accept_join_message) {
                Ok(_) => {
                    log_info!(
                        logger,
                        "Usuario '{}' agregado al documento '{}'",
                        user,
                        channel
                    );
                }
                Err(e) => {
                    log_error!(
                        logger,
                        "Error al agregar usuario al documento '{}': {}",
                        channel,
                        e
                    );
                }
            }
        }
    }
}

fn handle_exit_message(
    logger: Sender<Vec<u8>>,
    files: ArcMutexFilesHashmap,
    router: ArcMutexRedisRouter,
    channel: &str,
    user: &str,
) {
    //  format exit|<user>
    let mut router_locked = match router.lock(){
        Ok(router_locked) => router_locked,
        Err(_) => return,
    };    let message = format!("SREM {{{}}}users {}", channel, user);
    let _ = router_locked.send_command_message(&message);
    let message = if let Ok(mut result_file_lock) = files.lock() {
        if let Some(file) = result_file_lock.get_mut(channel) {
        file.remove_user(user);
        let users = file.get_users_joined();
        log_info!(
            logger,
            "Usuario '{}' salio del documento '{}'",
            user,
            channel
        );
        format!("active_document_users|{}", users)
        }else{
            "".to_string()
        }
    } else {
        "".to_string()
    };
    let _ = router_locked.publish_to_channel_without_response(channel, &message);
}

fn build_accept_join_message(file: &dyn File) -> String {
    format!(
        "{}|{}|{}",
        TYPE_ACCEPT_JOIN,
        file.get_users_joined(),
        file.get_serialized_content()
    )
}
