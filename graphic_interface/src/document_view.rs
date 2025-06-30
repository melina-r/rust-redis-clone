use std::sync::{mpsc::{self, Receiver, Sender}, Arc, Mutex};
use crate::utils;
use diff::diff::*;
use eframe::{egui, App, Frame};
use microservice::redis_router::RedisRouter;
use protocol::resp_value::RespValue;

pub struct DocumentEditor {
    receiver: Arc<Mutex<Receiver<RespValue>>>,
    ui_receiver: Receiver<Vec<String>>,
    last_response: String,
    content: String,
    diff_text: String,
    router: RedisRouter,
    document_name: String,
    user: String,
    active_users: String
}

impl DocumentEditor {
    pub fn new(user: String, name: String) -> Self{
        let mut router = RedisRouter::new_one_channel(&name).unwrap();
        let _ = router.subscribe_to_channel(&name);
        let message = format!("join|{}", user);
        let receiver = router.get_pubsub_receiver();
        router.publish_to_channel(&name, &message).unwrap();
        let (ui_sender, ui_receiver) = mpsc::channel::<Vec<String>>();        
        let docx_app = Self {
            receiver,
            ui_receiver,
            last_response: String::new(),
            content: String::new(),
            diff_text: String::new(),
            user,
            document_name: name.clone(),
            router,
            active_users: String::new(),
        };
        docx_app.start_thread(ui_sender);
        docx_app
    }

    fn apply_diff(&mut self, message: Vec<String>) -> Option<()>{
        let instruction: &String = message.get(2)?;
        let instruction_vec = instruction.splitn(3, '|').collect::<Vec<&str>>();
        println!("{instruction}");
        match instruction_vec[0]{
            "update" => if instruction_vec[1] != self.user{
                let diff_ops = parse_string_to_vec_diff_ops(instruction_vec[2]);
                self.content = apply_diff_ops_lcs(self.content.as_str(), &diff_ops)
            },
            "accept_join" => {self.content = instruction_vec[2].to_string();
                self.active_users = instruction_vec[1].to_string()},
            "active_document_users" => self.active_users = instruction_vec[1].to_string(),
            &_ => return None,
        }

        Some(())
    }

    fn start_thread(&self, ui_sender: Sender<Vec<String>>){
            let rx = {
                    self.router.get_pubsub_receiver().clone()
                };

            std::thread::spawn(move || {
                let rx = rx.lock().unwrap();
                for resp_val in rx.iter() {
                    if let Some(value) = utils::parse_messsage(resp_val) { 
                        let _ = ui_sender.send(value.clone());
                    } 
                } 
            });
        }
}

impl App for DocumentEditor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        while let Ok(value) = self.ui_receiver.try_recv() {
            self.apply_diff(value);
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

            let response = ui.add(
                egui::TextEdit::multiline(&mut self.content)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(25)
                    .desired_width(f32::INFINITY),
            );            
            if response.changed() {
                let vec_diff = lcs_diff(&old_content, self.content.as_str());
                self.diff_text = parse_vec_diff_ops_to_string(&vec_diff);
                self.router.publish_to_channel_without_response(
                    &self.document_name,
                    &format!("update|{}|{}", self.user, self.diff_text),
                ).unwrap();
            }
            ui.label(self.diff_text.clone());
        });
    }
}
