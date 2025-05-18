
use std::{net::Shutdown, sync::{Arc, Mutex}, thread};

mod egui_client_document;
mod egui_client_commands;

use client::client::Client;
use protocol::resp_value::RespValue;
use eframe::egui::{self, Widget};
use egui_client_document::EguiClientDocument;
use egui_client_commands::EguiClientCommand;


fn main() {
    let native_options = eframe::NativeOptions::default();
    let mut value = String::new();
    let boxed_value = Box::new(&mut value);
    
    let choose_egui = EguiChoose::new(boxed_value);
    let boxed = Box::new(choose_egui);
    
    let _ =eframe::run_native(
        " Choose Commands or Pub/Sub", 
        native_options.clone(), 
    Box::new(|_| Ok(boxed)));
    
    match value.as_str(){
        "comandos" => {let _ = eframe::run_native(
                        " Do what you have to", 
                        native_options.clone(), 
                        Box::new(|cc| Ok(Box::new(EguiClientCommand::new()))));},   
        "channels" => {let _ = eframe::run_native(
                        " Do what you have to", 
                        native_options.clone(), 
                        Box::new(|cc| Ok(Box::new(EguiClientDocument::new()))));},   
        _ => (),
    }
}

struct EguiChoose <'a>{
    value: Box<&'a mut String>,
}  

impl <'a> EguiChoose <'a>{
    fn new(value: Box<&'a mut String>) -> Self {
        Self{
            value
        }
    }
}

impl eframe::App for EguiChoose <'_> {
   fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame){
       egui::CentralPanel::default().show(ctx, |ui| {
           ui.heading("Choose if you want to interact with commands or with Pub/Sub");
            ui.vertical(|ui| {            
                if ui.button("Commands").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    (self.value).push_str("comandos");

                }
                if ui.button("Pub/Sub").clicked(){
                    (self.value).push_str("channels");
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
       });
   }
}
struct EguiClient{
    client: Client,
    message: String,
    server_response: Arc<Mutex<String>>,
}

impl EguiClient {
    fn new() -> Self {
        let response_to_print = Arc::new(Mutex::new(String::new()));
        let ec = Self{
            client: Client::new().unwrap(),
            message: String::new(),
            server_response: response_to_print,
        };
        ec.read_responses_for_gui();
        ec
    }
}

impl eframe::App for EguiClient {
   fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
       egui::CentralPanel::default().show(ctx, |ui| {
           ui.heading("Command Test with Server");
            ui.vertical(|ui| {
                ui.label("Message for the server: ");
                egui::ScrollArea::vertical()
                .max_height(150.)
                .stick_to_bottom(true)
                .enable_scrolling(true)
                .show(ui, |ui| {
                    egui::TextEdit::multiline(&mut self.message)
                    .clip_text(true)
                    .desired_width(ui.available_width())
                    .desired_rows(10)
                    .ui(ui)
                });
            });
            ui.vertical(|ui| {
                let response_text = match self.server_response.lock() {
                    Ok(guard) => guard.clone(),
                    Err(_) => "Error reading response".to_string(),
                    };                
                ui.label(response_text);            
            });
       });
   }
}

impl EguiClient{
    fn first_message(&mut self, message: String){
        let trimmed = message.trim();
        let _ = self.client.send_message(trimmed);
    }

    fn send_message(&mut self){
        let trimmed = self.message.trim();
        let _ = self.client.send_message(trimmed);
    }

    pub fn read_responses_for_gui(&self) {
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


