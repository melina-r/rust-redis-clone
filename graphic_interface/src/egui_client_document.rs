use std::{net::Shutdown, sync::{Arc, Mutex}, thread};
use client::client::Client;
use protocol::{resp_value::RespValue};
use eframe::egui::{self, FontId, Widget};

pub struct EguiClientDocument{
    client: Client,
    message: String,
    server_response: Arc<Mutex<String>>,
    ignore_next_update: Arc<Mutex<bool>>,
}



impl EguiClientDocument {
    pub fn new() -> Self {
        let response_to_print = Arc::new(Mutex::new(String::new()));
        let mut ec = Self{
            client: Client::new().unwrap(),
            message: String::new(),
            server_response: response_to_print,
            ignore_next_update: Arc::new(Mutex::new(false))
        };
        let _ = ec.client.send_message("channels");
        ec.first_message();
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

impl Default for EguiClientDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for EguiClientDocument {
   fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {

        /* 
        uso server_response como una especie de estado actual del documento 
        si este documento es igual a lo que esta en el edit_text, no hay que cambiar el edit_text
        esto es porque probablemente el edit_text cambio y mando el cambio al canal

        En caso de haber algo distinto entre el edit_text y el documento, ponemos el flag en true,
        para que no se envien cambios al canal, ya que este caso significaria que se recibio un cambio 
        de otro cliente y no hay que volver a enviarlo
        */
        if let Ok(guard) = self.server_response.lock() {
            if *guard != self.message {
                println!("guard: {}", *guard);
                println!("message actual: {}", self.message);
                self.message = guard.clone();
                if let Ok(mut flag) = self.ignore_next_update.lock() {
                    *flag = true;
                }
            }
        }


       egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                ui.heading("Document view, changes will impact on all clients suscribed to document");

                egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .max_width(ui.available_width())
                .stick_to_bottom(true)
                .enable_scrolling(true)
                .show(ui, |ui| {
                    let text_edit = egui::TextEdit::multiline(&mut self.message).font(FontId::new(20., egui::FontFamily::Proportional))
                    .desired_width(ui.available_width())
                    .desired_rows(10)
                    .ui(ui);
                    if text_edit.changed(){
                        println!("CHANGED");
                        if let Ok(mut guard) = self.server_response.lock() {
                            //actualizamos el estado que tenemos del documento, que esto creo que podria estar en el else de abajo
                            println!("Nuevo message: {}", self.message.clone());
                            *guard = self.message.clone();
                        }
                        let ignore_clone = *self.ignore_next_update.lock().unwrap();
                        if ignore_clone {
                            let mut ignore = self.ignore_next_update.lock().unwrap();
                            *ignore = false;
                        } else {
                            //si ignore_clone es false, significa que el estado cambio porque fue una escritura del usuario
                            self.send_message(); // ← ahora sí funciona
                            println!("MESSAGE: {}", self.message);
                        }
                    }
                    
                });
            });
            ui.vertical(|_ui| {
                /* let response_text = match self.server_response.lock() {
                    Ok(guard) => guard.clone(),
                    Err(_) => "Error reading response".to_string(),
                    };                
                ui.label(response_text.clone());     
                self.message = response_text;        */
            });
       });
   }
}



impl EguiClientDocument{
    fn first_message(&mut self/* , message: String */){
        /* let trimmed = message.trim(); */
        println!("subscribe document");
        let _ = self.client.send_message("subscribe document");
    }

    fn send_message(&mut self){
        //let trimmed = self.message.trim();
        println!("publish document \"{}\"", self.message);
        let _ = self.client.send_message(&format!("publish document \"{}\"", self.message));
    }

    pub fn read_responses_for_gui(&self) {
        let stream_result = self.client.stream.try_clone();
        let response_shared = Arc::clone(&self.server_response);
        let _ignore_next_update_shared = Arc::clone(&self.ignore_next_update);

        if let Ok(mut stream) = stream_result {
            thread::spawn(move || {
                //let mut response = Client::get_response_resp_value(&mut stream);
                loop {
                    match Client::get_response_resp_value(&mut stream) {
                        Ok(Some(resp_value)) => {

                            match resp_value {
                                RespValue::Array(Some(ref items)) if items.len() >= 3 => {
                                    match (&items[0], &items[1], &items[2]) {
                                        (RespValue::BulkString(Some(cmd)), _, RespValue::BulkString(Some(msg)))
                                            if cmd == "message" =>
                                        {
                                            // actualizar shared state acá
                                            println!("[MENSAJE RECIBIDO] {}", &msg);
            
                                            if let Ok(mut guard) = response_shared.lock() {
                                                guard.clear();
                                                guard.push_str(msg);
                                                /* if *guard == *msg {
                                                    // No hace falta actualizar, pero sí ignorar el siguiente update
                                                    if let Ok(mut flag) = ignore_next_update_shared.lock() {
                                                        *flag = true;
                                                    }
                                                } else {
                                                } */
                                            }
                                        }
                                        _ => {
                                            eprintln!("[ERROR] Estructura de mensaje inválida: {:?}", items);
                                        }
                                    }
                                }

                                _ => {
                                    eprintln!("[ERROR] RespValue no es un array válido de pubsub: {:?}", resp_value);
                                }
                            }

                            /* if let Ok(mut guard) = response_shared.lock() {
                                guard.clear();
                                guard.push_str(&format!("{:?}", resp_value)); 
                            } */
                        }
                        Ok(None) => {
                            println!("[INFO] Socket cerrado por el servidor.");
                            break;
                        }
                        Err(_e) => {
                            eprintln!("[ERROR]" /* {:?}", e */);
                        }
                    }
                }
                let _ = stream.shutdown(Shutdown::Both);
            });
        }
    }
/*     pub fn read_responses_for_gui(&self) {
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

