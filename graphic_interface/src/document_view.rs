use diff::diff::{lcs_diff, parse_vec_diff_ops_to_string};
use eframe::{egui, App, Frame, CreationContext};
use egui::Vec2;
use microservice::redis_router::RedisRouter;

pub struct DocumentEditor {
    content: String,
    diff_text: String,
    router: RedisRouter,
    name: String,
    user: String,
}

impl Default for DocumentEditor {
    fn default() -> Self {
        let mut router = RedisRouter::new().unwrap();
        let name = "TEST".to_string();
        let _ = router.subscribe_to_channel(&name);
        router.publish_to_channel(&name, "join|TEST").unwrap();
        Self {
            content: String::new(),
            diff_text: String::new(),
            user: "TEST".to_string(),
            name: name.clone(),
            router: router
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
                self.router.publish_to_channel(
                    &self.name,
                    &format!("update|{}|{}", self.user, self.content),
                ).unwrap();
            }
            ui.label(self.diff_text.clone());
        });
    }
}
