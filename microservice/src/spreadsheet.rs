use std::collections::HashMap;

use diff::diff::*;
use protocol::resp_value::RespValue;

use crate::utils::{FilesHashmap, PROP_USERS_NAME, SPREADSHEETS_REDIS_KEY, get_key_for_document};
use crate::{errors::MicroserviceError, file::File, redis_router::RedisRouter};

pub struct SpreadSheet {
    pub name: String,
    pub users: Vec<String>,
    pub cell_map: HashMap<String, String>,
}

impl SpreadSheet {
    pub fn new(name: &str, _username: &str) -> SpreadSheet {
        let users = vec![];

        SpreadSheet {
            name: name.to_string(),
            cell_map: HashMap::new(),
            users,
        }
    }
}

impl File for SpreadSheet {
    fn save_new_file(
        &self,
        router: &mut RedisRouter,
        spread_sheets: &mut FilesHashmap,
        username: &str,
    ) -> Result<(), String> {
        //Primero guardamos el nombre del documento en la lista de documentos
        let name = &self.name;
        let message = format!("LPUSH {} {}", SPREADSHEETS_REDIS_KEY, name);
        let local_spread_sheet = SpreadSheet::new(name, username);
        match router.send_command_message(&message) {
            Ok(value) => {
                match value {
                    RespValue::Integer(_) => {
                        // Luego, guardamos el documento con su contenido vacío
                        match self.save_state(router) {
                            Ok(_) => {
                                spread_sheets
                                    .insert(name.to_string(), Box::new(local_spread_sheet));
                                Ok(())
                            }
                            Err(e) => {
                                Err(format!("Error al guardar la nueva hoja de calculo: {}", e))
                            }
                        }
                    }
                    RespValue::Error(e) => {
                        Err(format!("Error al guardar la nueva hoja de calculo: {}", e))
                    }
                    _ => {
                        Err("Respuesta inesperada al guardar la nueva hoja de calculo".to_string())
                    }
                }
            }
            Err(e) => Err(format!("Error al guardar la nueva hoja de calculo: {}", e)),
        }
    }

    fn update_content(&mut self, cell_and_diff: &str) {
        let cell_and_diff = cell_and_diff[1..cell_and_diff.len() - 1].to_string();
        let parts: Vec<&str> = cell_and_diff.splitn(2, '|').collect::<Vec<&str>>();
        let cell = parts[0];
        let diff_op = parts[1];
        let vec_diff = parse_string_to_vec_diff_ops(diff_op);
        let cell_current_content = self.cell_map.get(cell).unwrap_or(&String::new()).clone();
        let new_content = apply_diff_ops_lcs(&cell_current_content, &vec_diff);
        if new_content.is_empty() {
            self.cell_map.remove(cell);
            return;
        }
        self.cell_map.insert(cell.to_string(), new_content);
    }

    fn add_user(&mut self, username: &str) {
        if !self.users.contains(&username.to_string()) {
            self.users.push(username.to_string());
        }
    }

    fn remove_user(&mut self, username: &str) {
        if let Some(pos) = self.users.iter().position(|x| x == username) {
            self.users.remove(pos);
        }
    }

    fn get_users_joined(&self) -> String {
        self.users.join(",")
    }

    fn is_user_joined(&self, username: &str) -> bool {
        self.users.contains(&username.to_string())
    }

    fn get_serialized_content(&self) -> String {
        let mut content = String::new();
        for (cell, value) in &self.cell_map {
            content.push_str(&format!("{},<{}>,", cell, value));
        }
        content
    }

    fn save_state(&self, router: &mut RedisRouter) -> Result<(), String> {
        _save_state(self, router)
    }

    fn replace_content(&mut self, _new_content: &str){}
}

fn _save_state(spread_sheet: &SpreadSheet, router: &mut RedisRouter) -> Result<(), String> {
    match update_spreadsheet_cells_keys_in_redis(router, spread_sheet) {
        Ok(_) => match update_spreadsheet_users_in_redis(router, spread_sheet) {
            Ok(_) => match update_spreadsheet_cells_in_redis(router, spread_sheet) {
                Ok(_) => Ok(()),
                Err(e) => Err(format!(
                    "Error al actualizar las celdas del documento: {}",
                    e
                )),
            },
            Err(e) => Err(format!(
                "Error al actualizar los usuarios del documento: {}",
                e
            )),
        },
        Err(e) => Err(format!("Error al actualizar las celdas usadas: {}", e)),
    }
}

pub fn save_new_file(
    router: &mut RedisRouter,
    spread_sheets: &mut FilesHashmap,
    name: &str,
    username: &str,
) -> Result<(), String> {
    //Primero guardamos el nombre del documento en la lista de documentos
    let message = format!("LPUSH {} {}", SPREADSHEETS_REDIS_KEY, name);
    let local_spread_sheet = SpreadSheet::new(name, username);
    match router.send_command_message(&message) {
        Ok(value) => {
            match value {
                RespValue::Integer(_) => {
                    // Luego, guardamos el documento con su contenido vacío
                    match _save_state(&local_spread_sheet, router) {
                        Ok(_) => {
                            spread_sheets.insert(name.to_string(), Box::new(local_spread_sheet));
                            Ok(())
                        }
                        Err(e) => Err(format!("Error al guardar la nueva hoja de calculo: {}", e)),
                    }
                }
                RespValue::Error(e) => {
                    Err(format!("Error al guardar la nueva hoja de calculo: {}", e))
                }
                _ => Err("Respuesta inesperada al guardar la nueva hoja de calculo".to_string()),
            }
        }
        Err(e) => Err(format!("Error al guardar la nueva hoja de calculo: {}", e)),
    }
}

pub fn update_spreadsheet_cells_keys_in_redis(
    router: &mut RedisRouter,
    spread_sheet: &SpreadSheet,
) -> Result<(), String> {
    let name = &spread_sheet.name;
    let used_cells: Vec<_> = spread_sheet.cell_map.keys().cloned().collect();
    let key_used_cells = get_key_for_document(name, "used_cells");

    // Primero, eliminamos las celdas usadas anteriormente
    let message_remove = format!("LTRIM {} 0 -1", key_used_cells);
    match router.send_command_message(&message_remove) {
        Ok(_) => {
            // Luego, agregamos las nuevas celdas usadas
            if used_cells.is_empty() {
                return Ok(());
            }
            let mut message = format!("LPUSH {}", key_used_cells);
            for key in used_cells {
                message.push_str(&format!(" {}", key));
            }
            match router.send_command_message(&message) {
                Ok(_) => Ok(()),
                Err(e) => Err(format!("Error al agregar celdas usadas: {}", e)),
            }
        }
        Err(e) => Err(format!("Error al eliminar celdas usadas: {}", e)),
    }
}

pub fn update_spreadsheet_cells_in_redis(
    router: &mut RedisRouter,
    spread_sheet: &SpreadSheet,
) -> Result<(), String> {
    if spread_sheet.cell_map.is_empty() {
        return Ok(()); // No hay celdas que actualizar
    }
    let message = get_mset_cells_message(spread_sheet);
    match router.send_command_message(message.as_str()) {
        Ok(value) => match value {
            RespValue::SimpleString(_) => Ok(()),
            RespValue::Error(e) => Err(format!("Error en Redis al actualizar las celdas: {}", e)),
            _ => Err("Respuesta inesperada de Redis al actualizar las celdas".to_string()),
        },
        Err(e) => Err(format!(
            "Error al enviar el mensaje de actualizacion de celdas: {}",
            e
        )),
    }
}

pub fn get_mset_cells_message(spread_sheet: &SpreadSheet) -> String {
    let mut message = String::from("MSET ");
    for (cell, content) in &spread_sheet.cell_map {
        let cell_slot = format!("{{{}}}{}", spread_sheet.name, cell);
        message.push_str(&format!("{} \"{}\" ", cell_slot, content));
    }
    message.trim_end().to_string()
}

pub fn update_spreadsheet_users_in_redis(
    router: &mut RedisRouter,
    spread_sheet: &SpreadSheet,
) -> Result<(), String> {
    let users: String = spread_sheet.get_users_joined();
    let name = &spread_sheet.name;
    let add_users_message = get_key_for_document(name, PROP_USERS_NAME);
    let message = format!("SADD {} {}", add_users_message, users);
    match router.send_command_message(&message) {
        Ok(_) => Ok(()),
        Err(e) => Err(format!(
            "Error al actualizar usuarios de la hoja de calculo: {}",
            e
        )),
    }
}

pub fn get_existing_files(
    router: &mut RedisRouter,
    files: &mut FilesHashmap,
) -> Result<(), MicroserviceError> {
    let message = format!("LRANGE {} 0 -1", SPREADSHEETS_REDIS_KEY);
    let resp = router.send_command_message(&message).unwrap_or(RespValue::Error("Error enviando comando.".to_string()));

    match resp {
        RespValue::Array(Some(items)) => {
            for item in items {
                if let RespValue::BulkString(Some(file_name)) = item {
                    let used_cells = match get_spreadsheet_used_cells(router, &file_name) {
                        Ok(cells) => cells,
                        Err(_) => continue, // Si esto tira error, continuar con el siguiente item
                    };

                    let cell_map = if !used_cells.is_empty() {
                        match get_spreadsheet_content(router, &file_name, &used_cells) {
                            Ok(map) => map,
                            Err(_) => continue, // Si esto tira error, continuar con el siguiente item
                        }
                    } else {
                        HashMap::new()
                    };

                    let users = match get_spreadsheet_users(router, &file_name) {
                        Ok(u) => u,
                        Err(_) => continue, // Si esto tira error, continuar con el siguiente item
                    };

                    let spreadsheet = SpreadSheet {
                        name: file_name.clone(),
                        users,
                        cell_map,
                    };
                    files.insert(file_name, Box::new(spreadsheet));
                } else {
                    return Err(MicroserviceError::UnexpectedRedisResponse);
                }
            }
            Ok(())
        }
        RespValue::Error(_s) => Ok(()), //Sería que no existe nada en la clave todavia pero esta bien
        _ => Err(MicroserviceError::UnexpectedRedisResponse),
    }
}

pub fn get_spreadsheet_users(
    router: &mut RedisRouter,
    file_name: &str,
) -> Result<Vec<String>, MicroserviceError> {
    let key = get_key_for_document(file_name, PROP_USERS_NAME);
    let message = format!("SMEMBERS {}", key);
    let resp = router.send_command_message(&message).unwrap_or(RespValue::Error("Error enviando comando.".to_string()));

    match resp {
        RespValue::Array(Some(items)) => {
            let mut users = Vec::new();
            for item in items {
                if let RespValue::BulkString(Some(user)) = item {
                    users.push(user);
                } else {
                    return Err(MicroserviceError::UnexpectedRedisResponse);
                }
            }
            Ok(users)
        }
        RespValue::Error(_) => {
            Ok(Vec::new()) /* Err(MicroserviceError::RedisError(s)) */
        }
        _ => Err(MicroserviceError::UnexpectedRedisResponse),
    }
}

pub fn get_spreadsheet_used_cells(
    router: &mut RedisRouter,
    file_name: &str,
) -> Result<Vec<String>, MicroserviceError> {
    let key = get_key_for_document(file_name, "used_cells");
    let message = format!("LRANGE {} 0 -1", key);
    let resp = router.send_command_message(&message).unwrap_or(RespValue::Error("Error enviando comando.".to_string()));

    match resp {
        RespValue::Array(Some(items)) => {
            let mut cells = Vec::new();
            for item in items {
                if let RespValue::BulkString(Some(cell)) = item {
                    cells.push(cell);
                } else {
                    return Err(MicroserviceError::UnexpectedRedisResponse);
                }
            }
            Ok(cells)
        }
        RespValue::Error(s) => Err(MicroserviceError::RedisError(s)),
        _ => Err(MicroserviceError::UnexpectedRedisResponse),
    }
}

pub fn get_spreadsheet_content(
    router: &mut RedisRouter,
    file_name: &str,
    cells: &Vec<String>,
) -> Result<HashMap<String, String>, MicroserviceError> {
    let mut message = String::from("MGET ");
    for cell in cells {
        let cell_slot = format!("{{{}}}{}", file_name, cell);
        message.push_str(&format!("{} ", cell_slot));
    }
    let resp = router.send_command_message(&message).unwrap_or(RespValue::Error("Error enviando comando.".to_string()));

    match resp {
        RespValue::Array(Some(items)) => {
            let mut content_map = HashMap::new();
            for (index, item) in items.iter().enumerate() {
                match item {
                    RespValue::BulkString(Some(value)) => {
                        let cell = cells[index].clone();
                        content_map.insert(cell, value.clone());
                    }
                    RespValue::BulkString(None) => {
                        // Si la celda no tiene valor, simplemente no la insertamos en el mapa
                        continue;
                    }
                    _ => {
                        return Err(MicroserviceError::UnexpectedRedisResponse);
                    }
                }
            }
            Ok(content_map)
        }
        RespValue::Error(s) => Err(MicroserviceError::RedisError(s)),
        _ => Err(MicroserviceError::UnexpectedRedisResponse),
    }
}
