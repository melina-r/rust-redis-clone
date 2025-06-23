use std::sync::mpsc;

use eframe::egui::{self, Vec2};
use graphic_interface::spreadsheet_view::SpreadsheetApp;
use graphic_interface::document_view::DocumentEditor;
use graphic_interface::username_view::UsernameApp;
use graphic_interface::menu_view::MainApp;

fn main() -> Result<(), eframe::Error> {
    
    let (tx, rx) = mpsc::channel();

    let app = UsernameApp::new(tx); // pasamos el sender

    eframe::run_native(
        "Login",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    if let Ok(username) = rx.recv() {
        println!("Usuario confirmado: {}", username);
        /* 
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size(Vec2::new(800.0, 600.0)),
            ..Default::default()
        };

        eframe::run_native(
            "Hoja de Cálculo",
            options,
            Box::new(|_cc| Ok(Box::new(SpreadsheetApp::new(username, "3.csv".to_string())))),
        )?;*/

        let options = eframe::NativeOptions::default();
        eframe::run_native(
            "Menu App",
            options,
            Box::new(|_cc| Ok(Box::new(MainApp::new(username)))),
        )?;
    };
    

    Ok(())

}


   /*
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(Vec2::new(800.0, 600.0))
            .with_title("Editor de Documentos"),
        ..Default::default()
        };

        eframe::run_native(
            "Editor de Documentos", // nombre de la app (solo por convención)
            options,
            Box::new(|_cc| Ok(Box::new(DocumentEditor::new(username, "3".to_string())))),
        )?;

    */

