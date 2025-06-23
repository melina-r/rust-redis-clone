use std::sync::mpsc::Sender;

use eframe::egui::{self, Align, FontId, RichText, TextStyle, Ui};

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

    fn try_send_and_close(&mut self, ui: &mut Ui) {
        let trimmed = self.username_input.trim().to_string();
        if !trimmed.is_empty() {
            if self.tx.send(trimmed).is_ok() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}


impl eframe::App for UsernameApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            if ui.button("🌓 Cambiar modo").clicked() {
            let is_dark = ctx.style().visuals.dark_mode;
            if is_dark {
                ctx.set_visuals(egui::Visuals::light());
            } else {
                ctx.set_visuals(egui::Visuals::dark());
            }
        }
        ui.add_space(20.0);
        
            ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                ui.group(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);

                        ui.label(
                            RichText::new("Ingresá tu nombre de usuario")
                                .heading()
                                .font(FontId::proportional(24.0))
                        );

                        ui.add_space(10.0);

                        let input = ui.add_sized(
                            [300.0, 36.0],
                            egui::TextEdit::singleline(&mut self.username_input)
                                .font(egui::FontId::proportional(20.0))
                                .horizontal_align(Align::Center),
                        );
                        if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            self.try_send_and_close(ui);
                        }

                        ui.add_space(15.0);

                        let button = ui.add_sized(
                            [150.0, 35.0],
                            egui::Button::new(
                                RichText::new("Confirmar")
                                    .strong()
                                    .size(18.00)
                            )
                        );

                        if button.clicked() {
                            self.try_send_and_close(ui);
                        }

                        ui.add_space(10.0);
                    });
                });
            });
        });
    }
}