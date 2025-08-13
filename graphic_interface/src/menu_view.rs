use std::sync::mpsc::Receiver;

use eframe::{
    App, Frame,
    egui::{self, FontId, TextEdit},
};
use microservice::{logs::logger::Logger, redis_router::RedisRouter};

use crate::{
    document_view::DocumentEditor, errors::GraphicInterfaceError, spreadsheet_view::SpreadsheetApp,
    utils,
};
use encrypted_connection::encryption::decrypt_message;

enum AppState {
    Menu,
    DocumentEditor(DocumentEditor),
    SpreadsheetApp(SpreadsheetApp),
}

pub struct MainApp {
    state: AppState,
    redis_router: RedisRouter,
    documents: Vec<String>,
    spreadsheets: Vec<String>,
    user: String,
    receiver: Receiver<Vec<u8>>,
    new_document_name: String,
    show_warning: bool,
    warning_message: String,
    active_doc: String,
}

impl MainApp {
    pub fn new(user: String) -> Result<Self, GraphicInterfaceError> {
        let addresses = utils::ADDRESSES.iter().map(|s| s.to_string()).collect();
        let router_logger = Logger::new(utils::ROUTER_LOG_FILE)
            .ok_or(GraphicInterfaceError::CantOpenRedisRouter)?;
        let (mut router, receiver) =
            match RedisRouter::new(addresses, false, router_logger.get_log_channel()) {
                Ok(redis_router) => redis_router,
                Err(_) => return Err(GraphicInterfaceError::CantOpenRedisRouter),
            };
        let _ = router.subscribe_to_channel_without_response("control_channel");
        if router
            .publish_to_channel_without_response("control_channel", "list_documents")
            .is_err()
        {
            println!("Error al enviar actualización de contenido");
        }
        Ok(Self {
            state: AppState::Menu,
            redis_router: router,
            documents: Vec::new(),
            spreadsheets: Vec::new(),
            user,
            receiver,
            new_document_name: String::new(),
            show_warning: false,
            warning_message: String::new(),
            active_doc: String::new(),
        })
    }

    fn actualizar_documentos(&mut self, message_vec: Vec<String>) {
        let instruction: &String = match message_vec.get(2) {
            Some(ins) => ins,
            None => return,
        };
        let instruction_vec = instruction.splitn(2, '|').collect::<Vec<&str>>();
        let documents = instruction_vec[1].split('|').collect::<Vec<&str>>();
        self.documents.clear();
        self.spreadsheets.clear();
        for doc in documents {
            if doc.contains(".docx") {
                self.documents.push(doc.to_string());
            } else if doc.contains(".csv") {
                self.spreadsheets.push(doc.to_string());
            }
        }
    }

    fn validate_creation(&mut self) {
        let document_name = self.new_document_name.trim();
        if !document_name.ends_with(".docx") && !document_name.ends_with(".csv") {
            self.show_warning = true;
            self.warning_message = "Extensión invalida. Solo se acepta .docx y .csv".to_string();
        } else if document_name.contains(' ') || document_name.contains('|') {
            self.show_warning = true;
            self.warning_message =
                "No se aceptan espacios o barras verticales en el nombre.".to_string();
        } else {
            let message = format!("create|{}|{}", self.user, self.new_document_name.trim());
            if self
                .redis_router
                .publish_to_channel_without_response("control_channel", &message)
                .is_err()
            {
                println!("Error al enviar actualización de contenido");
            }
            self.new_document_name.clear();
        }
    }
}

impl App for MainApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
        // Temporal para el próximo estado
        let mut next_state = None;

        while let Ok(data) = self.receiver.try_recv() {
            let msg_u8 = decrypt_message(&data).unwrap_or_else(|_| data.to_vec());
            let msg = String::from_utf8_lossy(&msg_u8).to_string();
            if let Some(value) = utils::parse_messsage(msg) {
                if let Some(val) = value.get(2) {
                    if val.contains("available_documents") {
                        self.actualizar_documentos(value)
                    }
                }
            }
        }

        match &mut self.state {
            AppState::Menu => {
                egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        utils::add_light_nigh_view_button(ctx, ui);

                        ui.add_space(ui.available_width() - 160.0);

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("↩️ Salir").size(18.0))
                                    .min_size(egui::vec2(160.0, 30.0)),
                            )
                            .clicked()
                        {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });

                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.add_space(20.0);
                    ui.heading("📄 Menú Principal");
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("📎 Nombre del nuevo documento:").heading());

                        ui.add(
                            TextEdit::singleline(&mut self.new_document_name)
                                .font(FontId::proportional(20.0))
                                .desired_width(300.0),
                        );

                        if ui
                            .add(egui::Button::new(
                                egui::RichText::new("➕ Crear documento").heading(),
                            ))
                            .clicked()
                            && !self.new_document_name.trim().is_empty()
                        {
                            self.validate_creation();
                        }
                    });
                    ui.separator();

                    if self.documents.is_empty() && self.spreadsheets.is_empty() {
                        ui.label("📭 No hay documentos disponibles.");
                    }

                    if !self.documents.is_empty() {
                        ui.label(egui::RichText::new("🗂 Documentos").heading().strong());
                        ui.add_space(5.0);
                        for doc_name in &self.documents {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new(doc_name).size(18.0))
                                        .min_size(egui::vec2(300.0, 30.0)),
                                )
                                .clicked()
                            {
                                let document_app = match DocumentEditor::new(
                                    self.user.clone(),
                                    doc_name.clone(),
                                ) {
                                    Ok(spread) => spread,
                                    Err(e) => {
                                        e.print();
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                        return;
                                    }
                                };
                                next_state = Some(AppState::DocumentEditor(document_app));
                                self.active_doc = doc_name.clone();
                            }
                        }
                        ui.separator();
                    }

                    if !self.spreadsheets.is_empty() {
                        ui.label(
                            egui::RichText::new("📊 Hojas de cálculo")
                                .heading()
                                .strong(),
                        );
                        ui.add_space(5.0);
                        for sheet_name in &self.spreadsheets {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new(sheet_name).size(18.0))
                                        .min_size(egui::vec2(300.0, 30.0)),
                                )
                                .clicked()
                            {
                                let spreadsheet_app = match SpreadsheetApp::new(
                                    self.user.clone(),
                                    sheet_name.clone(),
                                ) {
                                    Ok(spread) => spread,
                                    Err(e) => {
                                        e.print();
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                        return;
                                    }
                                };
                                next_state = Some(AppState::SpreadsheetApp(spreadsheet_app));
                                self.active_doc = sheet_name.clone();
                            }
                        }
                    }

                    if self.show_warning {
                        egui::Window::new("Advertencia")
                            .collapsible(false)
                            .resizable(false)
                            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                            .show(ctx, |ui| {
                                ui.label(&self.warning_message);
                                ui.with_layout(
                                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new("Cerrar")
                                                    .min_size(egui::vec2(60.0, 25.0)),
                                            )
                                            .clicked()
                                        {
                                            self.show_warning = false;
                                        }
                                    },
                                );
                            });
                    }
                });
            }

            AppState::DocumentEditor(editor) => {
                egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        utils::add_light_nigh_view_button(ctx, ui);

                        ui.add_space(ui.available_width() - 160.0);

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("← Volver al menú").size(18.0),
                                )
                                .min_size(egui::vec2(160.0, 30.0)),
                            )
                            .clicked()
                        {
                            let message = format!("exit|{}", self.user);
                            let _ = self
                                .redis_router
                                .publish_to_channel_without_response(&self.active_doc, &message);
                            next_state = Some(AppState::Menu);
                        }
                    });
                });

                editor.update(ctx, frame);
            }

            AppState::SpreadsheetApp(sheet) => {
                egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        utils::add_light_nigh_view_button(ctx, ui);

                        ui.add_space(ui.available_width() - 160.0);

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("← Volver al menú").size(18.0),
                                )
                                .min_size(egui::vec2(160.0, 30.0)),
                            )
                            .clicked()
                        {
                            let message = format!("exit|{}", self.user);
                            let _ = self
                                .redis_router
                                .publish_to_channel_without_response(&self.active_doc, &message);
                            next_state = Some(AppState::Menu);
                        }
                    });
                });

                sheet.update(ctx, frame);
            }
        }

        if let Some(new_state) = next_state {
            self.state = new_state;
        }
    }
}
