use crate::{errors::GraphicInterfaceError, utils};
use diff::diff::*;
use eframe::egui;
use encrypted_connection::encryption::decrypt_message;
use microservice::{logs::logger::Logger, redis_router::RedisRouter};
use std::{collections::HashMap, sync::mpsc::Receiver};

type CellKey = (usize, usize);

#[derive(Clone, Default)]
struct Cell {
    raw: String,
    raw_evaluated: String,
    display: String,
}

impl Cell {
    pub fn new(raw: String) -> Self {
        let raw_evaluated = Self::evaluate(&raw);
        Self {
            raw,
            raw_evaluated: raw_evaluated.clone(),
            display: raw_evaluated,
        }
    }

    fn evaluate(input: &String) -> String {
        if input.strip_prefix('=').is_some() {
            match meval::eval_str(&input[1..]) {
                Ok(result) => result.to_string(),
                Err(_) => "ERROR".to_string(),
            }
        } else {
            input.to_string()
        }
    }

    fn evaluate_itself(&mut self) {
        if self.raw.starts_with('=') {
            if let Ok(result) = meval::eval_str(&self.raw[1..]) {
                self.raw_evaluated = result.to_string();
            } else {
                self.raw_evaluated = "ERROR".to_string();
            }
        } else {
            self.raw_evaluated = self.raw.clone();
        }
    }

    #[allow(dead_code)]
    pub fn set_raw(&mut self, raw: String) {
        self.raw = raw.clone();
        self.display = Self::evaluate(&raw);
    }
}

#[derive(Default)]
struct Spreadsheet {
    pub cells: HashMap<CellKey, Cell>,
    rows: usize,
    cols: usize,
}
pub struct SpreadsheetApp {
    response_receiver: Receiver<Vec<u8>>,
    last_response: String,
    sheet: Spreadsheet,
    diff_text: String,
    router: RedisRouter,
    document_name: String,
    active_users: String,
    user: String,
}

impl SpreadsheetApp {
    pub fn new(user: String, name: String) -> Result<Self, GraphicInterfaceError> {
        let addresses = utils::ADDRESSES.iter().map(|s| s.to_string()).collect();
        let router_logger = Logger::new(utils::ROUTER_LOG_FILE)
            .ok_or(GraphicInterfaceError::CantOpenRedisRouter)?;
        let (mut router, receiver) =
            match RedisRouter::new(addresses, false, router_logger.get_log_channel()) {
                Ok(redis_router) => redis_router,
                Err(_) => return Err(GraphicInterfaceError::CantOpenRedisRouter),
            };
        let _ = router.subscribe_to_channel_without_response(&name);
        let message = format!("join|{}", user);
        match router.publish_to_channel_without_response(&name, &message) {
            Ok(_) => (),
            Err(e) => println!("{}", e),
        }
        let sheet = Spreadsheet {
            rows: 20,
            cols: 10,
            ..Default::default()
        };
        Ok(Self {
            response_receiver: receiver,
            last_response: String::new(),
            sheet,
            diff_text: String::new(),
            user,
            document_name: name.clone(),
            active_users: String::new(),
            router,
        })
    }

    fn apply_diff(&mut self, message: Vec<String>) -> Option<()> {
        let instruction: &String = message.get(2)?;
        let instruction_vec = instruction.splitn(3, '|').collect::<Vec<&str>>();
        match instruction_vec[0] {
            "update" => {
                if instruction_vec[1] != self.user {
                    if let Some((key, diff_ops)) =
                        self.parse_update_content(instruction_vec[2].to_string())
                    {
                        if let Some(cell) = self.sheet.cells.get_mut(&key) {
                            cell.raw = apply_diff_ops_lcs(cell.raw.as_str(), &diff_ops);
                            cell.evaluate_itself();
                        }
                    }
                }
            }
            "accept_join" => {
                self.sheet.cells = self.parse_complete_sheet(instruction_vec[2].to_string());
                self.active_users = instruction_vec[1].to_string()
            }
            "active_document_users" => self.active_users = instruction_vec[1].to_string(),
            &_ => return None,
        }

        Some(())
    }

    fn parse_update_content(&self, message: String) -> Option<((usize, usize), Vec<DiffOp>)> {
        let message = message[1..message.len() - 1].to_string();
        let (key_part, diff_part) = message.split_once('|')?;

        let mut keys = key_part.splitn(2, ':');

        let row = keys.next().and_then(|s| s.parse::<usize>().ok())?;

        let col = keys.next().and_then(|s| s.parse::<usize>().ok())?;

        let diff_ops = parse_string_to_vec_diff_ops(diff_part);

        Some(((row, col), diff_ops))
    }

    fn parse_complete_sheet(&self, mut message: String) -> HashMap<CellKey, Cell> {
        let mut resultado = Vec::new();

        while !message.is_empty() {
            if let Some(pos) = message.find(",<") {
                let celda = message[..pos].to_string();
                message = message.split_off(pos + 2); //quitamos <,

                if let Some(end_pos) = message.find(">,") {
                    let contenido = message[..end_pos].to_string();
                    message = message.split_off(end_pos + 2); // quitamos >,
                    resultado.push((celda, contenido));
                } else {
                    let contenido = message.trim_end_matches('>').to_string();
                    resultado.push((celda, contenido));
                    break;
                }
            } else {
                break;
            }
        }
        let mut cell_map: HashMap<CellKey, Cell> = HashMap::new();

        for (celda, contenido) in resultado {
            let mut keys = celda.splitn(2, ':');

            let row = match keys.next().and_then(|s| s.parse::<usize>().ok()) {
                Some(r) => r,
                None => continue,
            };

            let col = match keys.next().and_then(|s| s.parse::<usize>().ok()) {
                Some(c) => c,
                None => continue,
            };

            let cell = Cell::new(contenido);
            cell_map.insert((row, col), cell);
        }

        cell_map
    }
}

impl eframe::App for SpreadsheetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(data) = self.response_receiver.try_recv() {
            let msg_u8 = decrypt_message(&data).unwrap_or_else(|_| data.to_vec());
            let msg = String::from_utf8_lossy(&msg_u8).to_string();
            if let Some(value) = utils::parse_messsage(msg.clone()) {
                self.apply_diff(value);
            }
            self.last_response = msg;
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Hoja de cálculo simple");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Usuarios conectados:");
                ui.label(&self.active_users);
            });
            ui.add_space(8.0);

            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                egui::Grid::new("spreadsheet_grid")
                    .striped(true)
                    .spacing(egui::vec2(4.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("");
                        for col in 0..self.sheet.cols {
                            ui.label(format!("{}", (b'A' + col as u8) as char));
                        }
                        ui.end_row();

                        for row in 0..self.sheet.rows {
                            ui.label(format!("{}", row + 1));
                            for col in 0..self.sheet.cols {
                                let key = (row, col);
                                let cell = self.sheet.cells.entry(key).or_default();
                                let temp_buffer = cell.raw.clone();

                                let response = egui::TextEdit::singleline(&mut cell.display)
                                    .desired_width(60.0)
                                    .show(ui);

                                if response.response.changed() {
                                    cell.raw = cell.display.clone();
                                    let vec_diff = lcs_diff(&temp_buffer, &cell.raw);
                                    self.diff_text = parse_vec_diff_ops_to_string(&vec_diff);
                                    let cell_position = format!("{}:{}", key.0, key.1);
                                    if self
                                        .router
                                        .publish_to_channel_without_response(
                                            &self.document_name,
                                            &format!(
                                                "update|{}|<{}|{}>",
                                                self.user, cell_position, self.diff_text
                                            ),
                                        )
                                        .is_err()
                                    {
                                        println!("Error al enviar actualización de contenido");
                                    }
                                }

                                cell.evaluate_itself();
                                if !response.response.has_focus() {
                                    cell.display = cell.raw_evaluated.clone();
                                } else {
                                    cell.display = cell.raw.clone();
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    }
}
