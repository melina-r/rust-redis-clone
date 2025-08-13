use crate::utils;
use crate::{errors::GraphicInterfaceError, user_register_view::UserFormApp};
use eframe::egui::{self, Align, FontId, RichText, Ui};
use encrypted_connection::encryption::decrypt_message;
use microservice::logs::logger::Logger;
use microservice::redis_router::RedisRouter;
use std::sync::mpsc::{Receiver, Sender};

pub struct UsernameApp {
    username_input: String,
    password_input: String,
    show_password: bool,
    redis_router: RedisRouter,
    mensaje: Option<String>,
    receiver: Receiver<Vec<u8>>,
    sender_user_info: Sender<String>,
    state: AppState,
}

enum AppState {
    Main,
    UserRegister(UserFormApp),
}

impl UsernameApp {
    pub fn new(sender_user_info: Sender<String>) -> Result<Self, GraphicInterfaceError> {
        let addresses = utils::ADDRESSES.iter().map(|s| s.to_string()).collect();
        let router_logger = Logger::new(utils::ROUTER_LOG_FILE)
            .ok_or(GraphicInterfaceError::CantOpenRedisRouter)?;
        let (mut router, receiver) =
            match RedisRouter::new(addresses, false, router_logger.get_log_channel()) {
                Ok(redis_router) => redis_router,
                Err(_) => return Err(GraphicInterfaceError::CantOpenRedisRouter),
            };
        let _ = router.subscribe_to_channel_without_response("control_channel");
        Ok(Self {
            username_input: String::new(),
            password_input: String::new(),
            show_password: false,
            redis_router: router,
            mensaje: None,
            receiver,
            sender_user_info,
            state: AppState::Main,
        })
    }

    fn send_login_request(&mut self, _ui: &mut Ui) {
        let message = format!("login|{}|{}", self.username_input, self.password_input);
        let _ = self
            .redis_router
            .publish_to_channel_without_response("control_channel", &message);
    }

    fn validate_login(&mut self, value: String) -> bool {
        let instruction_vec = value.splitn(2, '|').collect::<Vec<&str>>();
        match instruction_vec[0] {
            "non_existent_user" => self.mensaje = Some("No existe ese usuario.".to_string()),
            "successful_login" => {
                self.mensaje = Some("Login exitoso.".to_string());
                if !instruction_vec[1].is_empty()
                    && self
                        .sender_user_info
                        .send(instruction_vec[1].to_string())
                        .is_ok()
                {
                    return true;
                }
            }
            "wrong_password" => self.mensaje = Some("Contraseña Incorrecta".to_string()),
            _ => (),
        }
        false
    }
}

impl eframe::App for UsernameApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let mut next_state = None;

        while let Ok(data) = self.receiver.try_recv() {
            let msg_u8 = decrypt_message(&data).unwrap_or_else(|_| data.to_vec());
            let msg = String::from_utf8_lossy(&msg_u8).to_string();
            if let Some(value) = utils::parse_messsage(msg) {
                if value[2].contains(&self.username_input)
                    && !self.username_input.is_empty()
                    && self.validate_login(value[2].clone())
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        match &mut self.state {
            AppState::Main => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    utils::add_light_nigh_view_button(ctx, ui);

                    ui.add_space(20.0);

                    ui.with_layout(
                        egui::Layout::centered_and_justified(egui::Direction::TopDown),
                        |ui| {
                            ui.group(|ui| {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(20.0);

                                    ui.label(
                                        RichText::new("Usuario:")
                                            .heading()
                                            .font(FontId::proportional(24.0)),
                                    );

                                    ui.add_space(10.0);

                                    let input = ui.add_sized(
                                        [300.0, 36.0],
                                        egui::TextEdit::singleline(&mut self.username_input)
                                            .font(egui::FontId::proportional(20.0))
                                            .horizontal_align(Align::Center),
                                    );
                                    if input.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    {
                                        self.send_login_request(ui);
                                    }

                                    ui.add_space(20.0);

                                    ui.label(
                                        RichText::new("Contraseña:")
                                            .heading()
                                            .font(FontId::proportional(24.0)),
                                    );

                                    ui.add_space(10.0);

                                    ui.add_sized(
                                        [300.0, 36.0],
                                        egui::TextEdit::singleline(&mut self.password_input)
                                            .font(egui::FontId::proportional(20.0))
                                            .horizontal_align(Align::Center)
                                            .password(!self.show_password),
                                    );

                                    ui.checkbox(&mut self.show_password, "Mostrar contraseña");

                                    ui.add_space(15.0);

                                    let button = ui.add_sized(
                                        [150.0, 35.0],
                                        egui::Button::new(
                                            RichText::new("Confirmar").strong().size(18.00),
                                        ),
                                    );

                                    if button.clicked()
                                        && !self.password_input.is_empty()
                                        && !self.username_input.is_empty()
                                    {
                                        self.send_login_request(ui);
                                    }

                                    ui.add_space(10.0);

                                    if ui.link("¿No tenés cuenta? Registrate").clicked() {
                                        let user_form = match UserFormApp::new() {
                                            Ok(user_form) => user_form,
                                            Err(e) => {
                                                e.print();
                                                ui.ctx().send_viewport_cmd(
                                                    egui::ViewportCommand::Close,
                                                );
                                                return;
                                            }
                                        };
                                        next_state = Some(AppState::UserRegister(user_form));
                                    }

                                    if let Some(msg) = &self.mensaje {
                                        ui.add_space(10.0);
                                        ui.label(msg);
                                    }
                                });
                            });
                        },
                    );
                });
            }
            AppState::UserRegister(user_form) => {
                egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        utils::add_light_nigh_view_button(ctx, ui);

                        ui.add_space(ui.available_width() - 160.0);

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("← Volver al menú").size(18.0),
                                )
                                .min_size(egui::vec2(160.0, 30.0)),
                            )
                            .clicked()
                        {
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
