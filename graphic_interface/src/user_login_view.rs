use std::sync::{mpsc::{self, Receiver, Sender}, Arc, Mutex};
use crate::utils;
use crate::user_register_view::UserFormApp;
use eframe::egui::{self, Align, FontId, RichText, Ui};
use microservice::redis_router::RedisRouter;
use protocol::resp_value::RespValue;

pub struct UsernameApp {
    username_input: String, 
    password_input: String,
    show_password: bool,
    redis_router: RedisRouter,
    mensaje: Option<String>,
    receiver: Arc<Mutex<Receiver<RespValue>>>,
    ui_receiver: Receiver<Vec<String>>,
    sender_user_info: Sender<String>,
    state: AppState,
    
}

enum AppState {
    Main,
    UserRegister(UserFormApp),
}

impl UsernameApp {
    
    pub fn new(sender_user_info: Sender<String>) -> Self {
        let router = RedisRouter::new_one_channel("control_channel").unwrap();
        let receiver = router.get_pubsub_receiver();
        let (ui_sender, ui_receiver) = mpsc::channel::<Vec<String>>();     
        let userlogin = Self {
            username_input: String::new(),
            password_input: String::new(),
            show_password: false,
            redis_router: router,
            mensaje: None,
            receiver,
            ui_receiver,
            sender_user_info,
            state: AppState::Main,
        };
        userlogin.start_thread(ui_sender);
        userlogin
    }

    fn send_login_request(&mut self, ui: &mut Ui) {
        let message = format!("login|{}|{}", self.username_input, self.password_input);
        let _ = self.redis_router.publish_to_channel("control_channel", &message);
    }

    fn validate_login(&mut self, value: String) -> bool{
        let instruction_vec = value.splitn(2, '|').collect::<Vec<&str>>();
        match instruction_vec[0] {
            "non_existent_user" => self.mensaje = Some("No existe ese usuario.".to_string()),
            "successful_login" => {self.mensaje = Some("Login exitoso.".to_string());
                                    if !instruction_vec[1].is_empty() && self.sender_user_info.send(instruction_vec[1].to_string()).is_ok() {
                                        return true;
                                    }}
            "wrong_password" => self.mensaje = Some("Contraseña Incorrecta".to_string()),
            _ => (),
        }
        false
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


impl eframe::App for UsernameApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let mut next_state = None;

        while let Ok(value) = self.ui_receiver.try_recv() {
            if value[2].contains(&self.username_input) && !self.username_input.is_empty(){ 
                if self.validate_login(value[2].clone()){
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        

        match &mut self.state{
            AppState::Main => {egui::CentralPanel::default().show(ctx, |ui| {
                utils::add_light_nigh_view_button(ctx, ui);
            
            ui.add_space(20.0);
            
                ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                    ui.group(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(20.0);

                            ui.label(
                                RichText::new("Usuario:")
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
                                self.send_login_request(ui);
                            }

                            ui.add_space(20.0);

                            ui.label(
                                RichText::new("Contraseña:")
                                    .heading()
                                    .font(FontId::proportional(24.0))
                            );

                            ui.add_space(10.0);

                            ui.add_sized(
                            [300.0, 36.0],
                            egui::TextEdit::singleline(&mut self.password_input)
                                .font(egui::FontId::proportional(20.0))
                                .horizontal_align(Align::Center).password(!self.show_password),
                            );  
                            
                            ui.checkbox(&mut self.show_password, "Mostrar contraseña");

                            ui.add_space(15.0);

                            let button = ui.add_sized(
                                [150.0, 35.0],
                                egui::Button::new(
                                    RichText::new("Confirmar")
                                        .strong()
                                        .size(18.00)
                                )
                            );

                            if button.clicked() && !self.password_input.is_empty() && !self.username_input.is_empty() {
                                self.send_login_request(ui);
                            }

                            ui.add_space(10.0);

                            if ui.link("¿No tenés cuenta? Registrate").clicked() {
                                next_state = Some(AppState::UserRegister(UserFormApp::new()));
                            }

                            if let Some(msg) = &self.mensaje {
                                ui.add_space(10.0);
                                ui.label(msg);
                            }

                        });
                    });
                });
            });},
            AppState::UserRegister(user_form) => {
                egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {

                        utils::add_light_nigh_view_button(ctx, ui);

                        ui.add_space(ui.available_width() - 160.0);

                        if ui.add(egui::Button::new(egui::RichText::new("← Volver al menú").size(18.0)).min_size(egui::vec2(160.0, 30.0))).clicked() {
                            next_state = Some(AppState::Main);
                        }
                    });
                });

                user_form.update(ctx, frame);
            }
        }
        if let Some(new_state) = next_state {
            self.state = new_state;
        }
    }
}