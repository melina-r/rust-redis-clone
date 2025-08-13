use crate::{errors::GraphicInterfaceError, utils};
use diff::diff::*;
use eframe::{App, Frame, egui};
use encrypted_connection::encryption::decrypt_message;
use microservice::{logs::logger::Logger, redis_router::RedisRouter};
use std::sync::mpsc::Receiver;

pub struct DocumentEditor {
    response_receiver: Receiver<Vec<u8>>,
    last_response: String,
    content: String,
    diff_text: String,
    router: RedisRouter,
    document_name: String,
    user: String,
    active_users: String,
    ai_input: String,
    ai_checkbox_enabled: bool,
    cursor_index: usize,
}

impl DocumentEditor {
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
        Ok(Self {
            response_receiver: receiver,
            last_response: String::new(),
            content: String::new(),
            diff_text: String::new(),
            user,
            document_name: name.clone(),
            router,
            active_users: String::new(),
            ai_input: String::new(),
            ai_checkbox_enabled: false,
            cursor_index: 0,
        })
    }

    fn apply_diff(&mut self, message: Vec<String>) -> Option<()> {
        let instruction: &String = message.get(2)?;
        let instruction_vec = instruction.splitn(3, '|').collect::<Vec<&str>>();
        println!("{instruction}");
        match instruction_vec[0] {
            "update" => {
                if instruction_vec[1] != self.user {
                    let diff_ops = parse_string_to_vec_diff_ops(instruction_vec[2]);
                    self.content = apply_diff_ops_lcs(self.content.as_str(), &diff_ops)
                }
            }
            "accept_join" => {
                self.content = unescape(instruction_vec[2]);
                self.active_users = instruction_vec[1].to_string()
            }
            "replace_content" => {
                self.content = unescape(instruction_vec[1]);
            }
            "active_document_users" => self.active_users = instruction_vec[1].to_string(),
            &_ => return None,
        }

        Some(())
    }
}

impl App for DocumentEditor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        while let Ok(data) = self.response_receiver.try_recv() {
            let msg_u8: Vec<u8> = decrypt_message(&data).unwrap_or_else(|_| data.to_vec());
            let msg = String::from_utf8_lossy(&msg_u8).to_string();
            if let Some(value) = utils::parse_messsage(msg.clone()) {
                self.apply_diff(value);
            }
            self.last_response = msg;
        }

        let old_content = self.content.clone();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Editor de Documentos");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Usuarios conectados:");
                ui.label(&self.active_users);
            });
            ui.add_space(8.0);

            let output = egui::TextEdit::multiline(&mut self.content)
                .font(egui::TextStyle::Monospace)
                .desired_rows(25)
                .desired_width(f32::INFINITY)
                .show(ui); // <--- usa `.show(ui)` en vez de `ui.add(...)`

            if let Some(cursor_range) = output.cursor_range {
                self.cursor_index = cursor_range.primary.ccursor.index;
            }

            if output.response.changed() {
                let vec_diff = lcs_diff(&old_content, self.content.as_str());
                self.diff_text = parse_vec_diff_ops_to_string(&vec_diff);
                if self
                    .router
                    .publish_to_channel_without_response(
                        &self.document_name,
                        &format!("update|{}|{}", self.user, self.diff_text),
                    )
                    .is_err()
                {
                    println!("Error al enviar actualización de contenido");
                }
            }

            ui.separator();
            ui.add_space(10.0);
            ui.heading("Asistente de IA");

            ui.label("Ingrese su prompt:");
            ui.text_edit_singleline(&mut self.ai_input);

            ui.horizontal(|ui| {
                ui.checkbox(&mut self.ai_checkbox_enabled, "Modificar todo el documento");

                if ui.button("Enviar a IA").clicked() {
                    let _ = match self.ai_checkbox_enabled {
                        true => {
                            let message = format!(
                                "ai_document|{}|{}|{}",
                                self.user, self.document_name, self.ai_input
                            );
                            self.router
                                .publish_to_channel_without_response("ai_channel", &message)
                        }
                        false => {
                            let message = format!(
                                "ai_prompt|{}|{}|{}|{}",
                                self.user, self.document_name, self.cursor_index, self.ai_input
                            );
                            self.router
                                .publish_to_channel_without_response("ai_channel", &message)
                        }
                    };
                }
            });
        });
    }
}
