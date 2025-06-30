use std::sync::{mpsc::Sender, mpsc::{self, Receiver}, Arc, Mutex};

use eframe::egui;
use microservice::redis_router::RedisRouter;
use protocol::resp_value::RespValue;

use crate::utils;

pub struct UserFormApp {
    nombre: String,
    mail: String,
    username: String,
    password: String,
    repeat_password: String,
    show_password: bool,
    mensaje: Option<String>,
    redis_router: RedisRouter,
    receiver: Arc<Mutex<Receiver<RespValue>>>,
    ui_receiver: Receiver<Vec<String>>,

}

impl UserFormApp{
    pub fn new() -> Self{
        let mut router = RedisRouter::new_one_channel("control_channel").unwrap();
        let receiver = router.get_pubsub_receiver();
        let (ui_sender, ui_receiver) = mpsc::channel::<Vec<String>>();     
        let userform = Self {
            nombre: String::new(),
            mail: String::new(),
            username: String::new(),
            password: String::new(),
            repeat_password: String::new(),
            show_password: false,
            mensaje: None,
            receiver,
            ui_receiver,
            redis_router: router,
        };
        userform.start_thread(ui_sender);
        userform
    }

    fn check_condition(&mut self, value: &str, label: &str) -> bool{
        if value.contains(' '){
            let message = format!("El campo {} no puede contener espacios", label);
            self.mensaje = Some(message);
            return false;
        }else if value.is_empty(){
            let message = format!("El campo {} no puede estar vacio", label);
            self.mensaje = Some(message);
            return false;
        }
        return true
    }

    fn clear_all(&mut self){
        self.nombre.clear();
        self.mail.clear();
        self.password.clear();
        self.repeat_password.clear();
        self.username.clear();
    }

    fn validate_new_user(&self, message: Vec<String>) -> bool{
        let instruction: &String = match message.get(2){
            Some(val) => val,
            None => return false,
        };
        let instruction_vec = instruction.splitn(2, '|').collect::<Vec<&str>>();
        instruction_vec[0] == "user_registered" && instruction_vec[1] == self.username
    }

    fn start_thread(&self, ui_sender: Sender<Vec<String>>){
            let rx = {
                    self.redis_router.get_pubsub_receiver().clone()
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

impl eframe::App for UserFormApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(value) = self.ui_receiver.try_recv() {
            match self.validate_new_user(value){
                true => {self.mensaje = Some("¡Usuario creado exitosamente!".to_string());
                    self.clear_all();}
                false => (),
            }
        }

        let mut style: egui::Style = (*ctx.style()).clone();

        style.text_styles = [
            (egui::TextStyle::Heading, egui::FontId::proportional(28.0)),
            (egui::TextStyle::Body, egui::FontId::proportional(20.0)),
            (egui::TextStyle::Button, egui::FontId::proportional(20.0)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(18.0)),
            (egui::TextStyle::Small, egui::FontId::proportional(16.0)),
        ]
        .into();

        ctx.set_style(style);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                ui.allocate_ui_with_layout(egui::vec2(400.0, 400.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(20))
                        .corner_radius(10.0)
                        .show(ui, |ui| {

                        ui.vertical_centered(|ui| {
                            ui.heading("Formulario de Registro");
                            ui.add_space(15.0);

                            ui.label("Nombre De Usuario");
                            ui.text_edit_singleline(&mut self.username);

                            ui.label("Nombre");
                            ui.text_edit_singleline(&mut self.nombre);

                            ui.label("Mail");
                            ui.text_edit_singleline(&mut self.mail);

                            ui.label("Contraseña:");
                            if self.show_password {
                                ui.text_edit_singleline(&mut self.password);
                            } else {
                                ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
                            }

                            ui.label("Repetir contraseña:");
                            if self.show_password {
                                ui.text_edit_singleline(&mut self.repeat_password);
                            } else {
                                ui.add(egui::TextEdit::singleline(&mut self.repeat_password).password(true));
                            }

                            ui.checkbox(&mut self.show_password, "Mostrar contraseña");

                            ui.add_space(15.0);

                            if ui.button("Crear Usuario").clicked() {
                                let result = self.check_condition(&self.password.clone(), "password") &
                                self.check_condition(&self.mail.clone(), "e-mail") &
                                self.check_condition(&self.username.clone(), "username") &
                                self.check_condition(&self.repeat_password.clone(), "repeat password");
                                if !result{}
                                else if self.nombre.is_empty(){
                                    self.mensaje = Some("El campo nombre no puede estar vacio".to_string());
                                }
                                else if self.password != self.repeat_password {
                                    self.mensaje = Some("Las contraseñas no coinciden.".to_string());
                                } else {
                                    let message = format!("register|{}|{}|{}|{}", self.username, self.password, self.nombre, self.mail);
                                    let _ = self.redis_router.publish_to_channel_without_response("control_channel", &message);
                                }
                                
                            }

                            if let Some(msg) = &self.mensaje {
                                ui.add_space(10.0);
                                ui.label(msg);
                            }
                        });
                    });
                });
            });
        });
    }
}