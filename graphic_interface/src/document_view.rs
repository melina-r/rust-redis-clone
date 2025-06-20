use diff::diff::{lcs_diff, parse_vec_diff_ops_to_string};
use eframe::{egui, App, Frame, CreationContext};
use egui::Vec2;

pub struct DocumentEditor {
    content: String,
    diff_text: String,
}

impl Default for DocumentEditor {
    fn default() -> Self {
        Self {
            content: String::new(),
            diff_text: String::new(),
        }
    }
}

impl App for DocumentEditor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        let old_content = self.content.clone();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Editor de Documentos");
            ui.separator();
            let response = ui.add(
                egui::TextEdit::multiline(&mut self.content)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(25)
                    .desired_width(f32::INFINITY),
            );            
            if response.changed() {
                let vec_diff = lcs_diff(&old_content, self.content.as_str());
                self.diff_text = parse_vec_diff_ops_to_string(&vec_diff);
            }
            ui.label(self.diff_text.clone());
        });
    }
}
