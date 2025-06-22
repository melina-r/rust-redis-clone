use std::sync::mpsc::Sender;

use eframe::egui;

pub struct UsernameApp {
    username_input: String,
    tx: Sender<String>,
}

impl UsernameApp {
    pub fn new(tx: Sender<String>) -> Self {
        Self {
            username_input: String::new(),
            tx,
        }
    }
}

impl eframe::App for UsernameApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {

            ui.label("Ingresá tu nombre de usuario:");
            ui.text_edit_singleline(&mut self.username_input);

            if ui.button("Confirmar").clicked() {
                let trimmed = self.username_input.trim().to_string();
                if !trimmed.is_empty() {
                    let _ = self.tx.send(trimmed); // enviamos el nombre
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        
        });
    }
}