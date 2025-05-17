use std::{net::Shutdown, sync::{Arc, Mutex}, thread};
use client::client::Client;
use eframe::egui::{self, Widget};

pub struct EguiClientDocument{
    client: Client,
    message: String,
    server_response: Arc<Mutex<String>>,
}



impl EguiClientDocument {
    pub fn new() -> Self {
        let response_to_print = Arc::new(Mutex::new(String::new()));
        let mut ec = Self{
            client: Client::new().unwrap(),
            message: String::new(),
            server_response: response_to_print,
        };
        let _ = ec.client.send_message(&"channels".to_string());
        ec.read_responses_for_gui();
        ec
    }

    /* fn read_responses_for_gui(&self) {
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
    } */
}



impl eframe::App for EguiClientDocument {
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
                    let response = egui::TextEdit::multiline(&mut self.message)
                    .clip_text(true)
                    .desired_width(ui.available_width())
                    .desired_rows(10)
                    .ui(ui);
                    if (response.changed()){
                        //TODO: mandar el nuevo mensaje al pub sub
                        println!("CHANGED");
                        self.send_message()
                    }
                });
            });
            ui.vertical(|ui| {
                let response_text = match self.server_response.lock() {
                    Ok(guard) => guard.clone(),
                    Err(_) => "Error reading response".to_string(),
                    };                
                ui.label(response_text.clone());     
                self.message = response_text;       
            });
       });
   }
}



impl EguiClientDocument{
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

