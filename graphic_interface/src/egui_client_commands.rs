use client::client::Client;
use eframe::egui::{self, FontId, Widget};
use std::{
    net::Shutdown,
    sync::{Arc, Mutex},
    thread,
};

pub struct EguiClientCommand {
    client: Client,
    message: String,
    server_response: Arc<Mutex<String>>,
    responses: String,
    received_response: bool,
}

impl eframe::App for EguiClientCommand {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Enter commands for the server (press enter to send):");
            ui.vertical(|ui| {
                if !self.received_response {
                    if let Ok(guard) = self.server_response.lock() {
                        self.responses.push_str(&guard);
                        self.received_response = true;
                    };
                }
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.message)
                        .font(FontId::new(18., egui::FontFamily::Proportional)),
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.responses.push('\n');
                    self.responses.push_str(&self.message);
                    self.responses.push('\n');
                    self.received_response = false;
                    self.send_message();
                    self.message.clear();
                }
                ui.add_space(15.);
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height())
                    .max_width(ui.available_width())
                    .stick_to_bottom(true)
                    .enable_scrolling(true)
                    .show(ui, |ui| {
                        egui::TextEdit::multiline(&mut self.responses)
                            .font(FontId::new(20., egui::FontFamily::Proportional))
                            .desired_width(ui.available_width())
                            .desired_rows(10)
                            .interactive(false)
                            .ui(ui)
                    });
            });
        });
    }
}

impl Default for EguiClientCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl EguiClientCommand {
    pub fn new() -> Self {
        let response_to_print = Arc::new(Mutex::new(String::new()));
        const SERVER_ADDR: &str = "127.0.0.1:6379";
        let mut ec = Self {
            client: Client::new(SERVER_ADDR).unwrap(),
            message: String::new(),
            server_response: response_to_print,
            responses: String::new(),
            received_response: false,
        };
        ec.read_responses_for_gui();
        let _ = ec.client.send_message("comandos");
        ec
    }

    fn send_message(&mut self) {
        let trimmed = self.message.trim();
        let _ = self.client.send_message(trimmed);
    }

    fn read_responses_for_gui(&self) {
        let stream_result = self.client.stream.try_clone();
        let response_shared = Arc::clone(&self.server_response);

        if let Ok(mut stream) = stream_result {
            thread::spawn(move || {
                let mut response = Client::get_response(&mut stream);
                while !response.is_empty() {
                    if let Ok(mut guard) = response_shared.lock() {
                        guard.clear();
                        guard.push_str(&response);
                    }
                    response = Client::get_response(&mut stream);
                }
                let _ = stream.shutdown(Shutdown::Both);
            });
        }
    }
}
