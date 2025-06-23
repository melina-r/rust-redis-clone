use eframe::{egui, App, Frame};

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
    documents: Vec<String>,
    spreadsheets: Vec<String>,
    user: String,
}

impl MainApp {
    pub fn new(user: String) -> Self {
        Self {
            state: AppState::Menu,
            documents: vec![
                "doc1".to_string(),
                "doc2".to_string(),
                "xd.docx".to_string(),
            ],
            spreadsheets: vec![
                "sheet1".to_string(),
                "3.csv".to_string(),
            ],
            user,
        }
    }
}

impl App for MainApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
    // Temporal para el próximo estado
    let mut next_state = None;

    match &mut self.state {
        AppState::Menu => {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Menú Principal");
                ui.separator();

                ui.label("Documentos:");
                for doc_name in &self.documents {
                    if ui.button(doc_name).clicked() {
                        next_state = Some(AppState::DocumentEditor(
                            DocumentEditor::new(self.user.clone(), doc_name.clone()),
                        ));
                    }
                }

                ui.separator();

                ui.label("Hojas de cálculo:");
                for sheet_name in &self.spreadsheets {
                    if ui.button(sheet_name).clicked() {
                        next_state = Some(AppState::SpreadsheetApp(
                            SpreadsheetApp::new(self.user.clone(), sheet_name.clone()),
                        ));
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

