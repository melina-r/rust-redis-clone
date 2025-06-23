use std::{fmt::format, sync::mpsc::Receiver};

use diff::diff::*;
use eframe::{egui, App, Frame, CreationContext};
use egui::Vec2;
use microservice::redis_router::RedisRouter;
use protocol::{parser::Parser, resp_value::RespValue};

pub struct DocumentEditor {
    response_receiver: Receiver<String>,
    last_response: String,
    content: String,
    diff_text: String,
    router: RedisRouter,
    document_name: String,
    user: String,
}

impl Default for DocumentEditor {
    fn default() -> Self {
        let mut router = RedisRouter::new().unwrap();
        let document_name = "3".to_string();
        let _ = router.subscribe_to_channel_without_response(&document_name);
        let receiver = router.start_reading_responses();
        router.publish_to_channel_without_response(&document_name, "join|TEST").unwrap();
        Self {
            response_receiver: receiver,
            last_response: String::new(),
            content: String::new(),
            diff_text: String::new(),
            user: "TEST".to_string(),
            document_name: document_name.clone(),
            router: router
        }
    }
}

impl DocumentEditor {
    pub fn new(user: String, name: String) -> Self{
        let mut router = RedisRouter::new().unwrap();
        let _ = router.subscribe_to_channel(&name);
        let message = format!("join|{}", user);
        router.publish_to_channel(&name, &message).unwrap();
        let receiver = router.start_reading_responses();
        Self {
            response_receiver: receiver,
            last_response: String::new(),
            content: String::new(),
            diff_text: String::new(),
            user: user,
            document_name: name.clone(),
            router: router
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

    fn close_connection(&mut self) {

    }

    fn apply_diff(&mut self, message: Vec<String>) -> Option<()>{
        let instruction: &String = match message.get(2){
            Some(ins) =>  ins,
            None => return None,
        };
        let instruction_vec = instruction.splitn(3, '|').collect::<Vec<&str>>();
        println!("{instruction}");
        match instruction_vec[0]{
            "update" => if instruction_vec[1] != self.user{
                let diff_ops = parse_string_to_vec_diff_ops(instruction_vec[2]);
                self.content = apply_diff_ops_lcs(self.content.as_str(), &diff_ops)
            },
            "accept_join" => self.content = instruction_vec[2].to_string(),
            &_ => return None,
        }

        Some(())
    }
}

impl App for DocumentEditor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        while let Ok(msg) = self.response_receiver.try_recv() {
            match self.parse_messsage(msg.clone()){
                Some(value) => {self.apply_diff(value);},
                None => (),
            }
            self.last_response = msg;
        }

        let old_content = self.content.clone();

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
                self.router.publish_to_channel_without_response(
                    &self.document_name,
                    &format!("update|{}|{}", self.user, self.diff_text),
                ).unwrap();
            }
            ui.label(self.diff_text.clone());
        });
    }
}
