use std::{
    io::{Read, Write}, net::{Shutdown, TcpStream}, sync::{Arc, Mutex}, thread
};

use client::client::Client;
use protocol::resp_value::RespValue;
use diff::diff::*;

use crate::{errors::MicroserviceError, file::File, redis_router::RedisRouter};
use crate::utils::{get_key_for_document, FilesHashmap, DOCUMENTS_REDIS_KEY, PROP_USERS_NAME, DocumentsHashmap};

pub struct Document {
    pub name: String,
    pub content: String,
    pub users: Vec<String>,
}

impl Document {
    pub fn new(name: &str, username: &str) -> Document {
    
        let content = String::new();
        let mut users = Vec::new();
        users.push(username.to_string());
    
        let document = Document {
            name: name.to_string(),
            content: content,
            users: users,
        };
    
        return document;
    
    }
}


impl File for Document {


    fn update_content(&mut self, diff_op: &str) {
        let vec_diff = parse_string_to_vec_diff_ops(diff_op);
        let new_content = apply_diff_ops_lcs(&self.content, &vec_diff);
        self.content = new_content;
    }

    fn add_user(&mut self, username: &str) {
        if !self.users.contains(&username.to_string()) {
            self.users.push(username.to_string());
        }
    }

    fn get_users_joined(&self) -> String {
        self.users.join(",")
    }

    fn is_user_joined(&self, username: &str) -> bool {
        self.users.contains(&username.to_string())
    }

    fn save_new_file(&self, router: &mut RedisRouter, documents: &mut FilesHashmap, username: &str) -> Result<(), String> {
        let name = self.name.as_str();
        save_new_document(router, documents, name, username)
    }

    fn save_state(&self, router: &mut RedisRouter) -> Result<(), String> {
        update_document(router, self)
    }

    fn get_serialized_content(&self) -> String {
        return self.content.clone();
    }

}

pub fn save_new_document(router: &mut RedisRouter, documents: &mut FilesHashmap, name: &str, username: &str) -> Result<(), String> {
    //Primero guardamos el nombre del documento en la lista de documentos
    let message = format!("LPUSH {} {}", DOCUMENTS_REDIS_KEY, name);
    let local_document = Document::new(name, username);
    match router.send_command_message(&message) {
        Ok(value) => {
            match value {
                RespValue::Integer(_) => {
                    // Luego, guardamos el documento con su contenido vacío
                    match update_document(router, &local_document) {
                        Ok(_) => {
                            documents.insert(name.to_string(), Box::new(local_document));
                            Ok(())
                        },
                        Err(e) => Err(format!("Error al guardar el nuevo documento: {}", e)),
                    }
                },
                RespValue::Error(e) => Err(format!("Error al guardar el nuevo documento: {}", e)),
                _ => Err("Respuesta inesperada al guardar el nuevo documento".to_string()),
            }
        },
        Err(e) => Err(format!("Error al guardar el nuevo documento: {}", e)),
    }
}

pub fn update_document(router: &mut RedisRouter, document: &Document) -> Result<(), String> {
    let name = &document.name;
    let content = &document.content;
    let users: String = document.get_users_joined();
    let key = get_key_for_document(name, "content");
    let message = format!("SET {} \"{}\"", key, content);
    match router.send_command_message(&message) {
        Ok(value) => {
            match value {
                RespValue::SimpleString(_) => {
                    let add_users_message = get_key_for_document(name, PROP_USERS_NAME);
                    let message = format!("SADD {} {}", add_users_message, users);
                    match router.send_command_message(&message) {
                        Ok(_) => {
                            Ok(())

                        },
                        Err(e) => Err(format!("Error al guardar usuarios del nuevo documento: {}", e)),
                    }
                },
                //Ok(()),
                RespValue::Error(e) => Err(format!("Error al actualizar el documento: {}", e)),
                _ => Err("Respuesta inesperada al actualizar el documento".to_string()),
            }
        },
        Err(e) => Err(format!("Error al actualizar el documento: {}", e)),
    }
}



