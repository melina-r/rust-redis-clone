use std::sync::mpsc::Receiver;

use eframe::{egui::{self, FontId, TextEdit}, App, Frame};
use microservice::redis_router::RedisRouter;
use protocol::{parser::Parser, resp_value::RespValue};

use crate::{document_view::DocumentEditor, spreadsheet_view::SpreadsheetApp};

// Importá tus structs DocumentEditor y SpreadsheetApp acá.
// (En tu código real, poné los use o módulos correspondientes.)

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
    receiver: Receiver<String>,
    new_document_name: String
}

impl MainApp {
    pub fn new(user: String) -> Self {
        let mut router = RedisRouter::new().unwrap();
        let _ = router.subscribe_to_channel("control_channel");
        router.publish_to_channel_without_response("control_channel", "list_documents").unwrap();
        let receiver = router.start_reading_responses();
        Self {
            state: AppState::Menu,
            redis_router: RedisRouter::new().unwrap(),
            documents: Vec::new(),
            spreadsheets: Vec::new(),
            user,
            receiver,
            new_document_name: String::new(),
        }
    }

    fn parse_messsage(&self, msg: String) -> Option<Vec<String>>{
        let mut parser = Parser::new();
        let parse_message =  match parser.parse(msg.as_bytes()){
            Ok((parse,_)) => parse,
            Err(_) => return None,
        };
        let mut vec_msg: Vec<String> = Vec::new();
        if let RespValue::Array(data) = parse_message{
            match data{
                Some(vec) => for element in vec{
                    if let RespValue::BulkString(s) = element{
                        match s {
                            Some(val) => vec_msg.push(val),
                            None => (),
                        }
                    }
                },
                None => return None,
            }
        }        
        Some(vec_msg)
    }

    fn actualizar_documentos(&mut self, message_vec: Vec<String>){
        let instruction: &String = match message_vec.get(2){
            Some(ins) =>  ins,
            None => return,
        };
        let instruction_vec = instruction.splitn(2, '|').collect::<Vec<&str>>();
        let documents = instruction_vec[1].split('|').collect::<Vec<&str>>();
        self.documents.clear();
        self.spreadsheets.clear();
        for doc in documents{
            if doc.contains(".docx"){
                self.documents.push(doc.to_string());
            }else{
                self.spreadsheets.push(doc.to_string());
            }
        }

    }
}

impl App for MainApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
    // Temporal para el próximo estado
    let mut next_state = None;
    
    while let Ok(msg) = self.receiver.try_recv() {
            match self.parse_messsage(msg.clone()){
                Some(value) => if let Some(val) = value.get(2){
                    if val.contains("available_documents"){
                        self.actualizar_documentos(value)
                }},
                None => (),
            }
    }

    match &mut self.state {
        AppState::Menu => {
            egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("🌓 Cambiar modo").size(18.0)).min_size(egui::vec2(140.0, 30.0))).clicked() {
                        let is_dark = ctx.style().visuals.dark_mode;
                        if is_dark {
                            ctx.set_visuals(egui::Visuals::light());
                        } else {
                            ctx.set_visuals(egui::Visuals::dark());
                        }
                    }

                    // Espaciado flexible
                    ui.add_space(ui.available_width() - 250.0); // ajustá según el ancho estimado de los botones

                    if ui.add(egui::Button::new(egui::RichText::new("🔄 Actualizar documentos").size(18.0)).min_size(egui::vec2(250.0, 30.0))).clicked() {
                        self.redis_router
                            .publish_to_channel_without_response("control_channel", "list_documents")
                            .unwrap();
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
                            .font(FontId::proportional(20.0)) // ⬅️ Cambiá el número para ajustar el tamaño
                            .desired_width(300.0),
                    );

                    if ui.add(egui::Button::new(egui::RichText::new("➕ Crear documento").heading())).clicked() {
                        if !self.new_document_name.trim().is_empty() {
                            let message = format!("create|{}|{}", self.user, self.new_document_name.trim());
                            self.redis_router
                                .publish_to_channel_without_response("control_channel", &message)
                                .unwrap();
                            self.new_document_name.clear(); // Limpiar el input
                            self.redis_router
                            .publish_to_channel_without_response("control_channel", "list_documents")
                            .unwrap();
                        }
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
                            .add(egui::Button::new(egui::RichText::new(doc_name).size(18.0)).min_size(egui::vec2(300.0, 30.0)))
                            .clicked()
                        {
                            next_state = Some(AppState::DocumentEditor(
                                DocumentEditor::new(self.user.clone(), doc_name.clone()),
                            ));
                        }
                    }
                    ui.separator();
                }

                if !self.spreadsheets.is_empty() {
                    ui.label(egui::RichText::new("📊 Hojas de cálculo").heading().strong());
                    ui.add_space(5.0);
                    for sheet_name in &self.spreadsheets {
                        if ui
                            .add(egui::Button::new(egui::RichText::new(sheet_name).size(18.0)).min_size(egui::vec2(300.0, 30.0)))
                            .clicked()
                        {
                            next_state = Some(AppState::SpreadsheetApp(
                                SpreadsheetApp::new(self.user.clone(), sheet_name.clone()),
                            ));
                        }
                    }
                }
            });
        }

        AppState::DocumentEditor(editor) => {
            egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
                if ui.button("← Volver al menú").clicked() {
                    
                    next_state = Some(AppState::Menu);
                }
            });

            editor.update(ctx, frame);
        }

        AppState::SpreadsheetApp(sheet) => {
            egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
                if ui.button("← Volver al menú").clicked() {
                    next_state = Some(AppState::Menu);
                }
            });

            sheet.update(ctx, frame);
        }
    }

    // Aplicar el cambio de estado fuera del `match`
    if let Some(new_state) = next_state {
        self.state = new_state;
    }
}

}

