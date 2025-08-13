use eframe::egui::{self, Ui};
use protocol::{parser::Parser, resp_value::RespValue};

pub fn add_light_nigh_view_button(ctx: &egui::Context, ui: &mut Ui) {
    if ui
        .add(
            egui::Button::new(egui::RichText::new("🌓 Cambiar modo").size(18.0))
                .min_size(egui::vec2(140.0, 30.0)),
        )
        .clicked()
    {
        let is_dark = ctx.style().visuals.dark_mode;
        if is_dark {
            ctx.set_visuals(egui::Visuals::light());
        } else {
            ctx.set_visuals(egui::Visuals::dark());
        }
    }
}

pub fn parse_messsage(msg: String) -> Option<Vec<String>> {
    let mut parser = Parser::new();
    let parse_message = match parser.parse(msg.as_bytes()) {
        Ok((parse, _)) => parse,
        Err(_) => return None,
    };
    let mut vec_msg: Vec<String> = Vec::new();
    if let RespValue::Array(data) = parse_message {
        match data {
            Some(vec) => {
                for element in vec {
                    if let RespValue::BulkString(Some(val)) = element {
                        vec_msg.push(val)
                    }
                }
            }
            None => return None,
        }
    }
    Some(vec_msg)
}

pub static ADDRESSES: &[&str] = &[
    "127.0.0.1:6379",
    "127.0.0.1:6389",
    "127.0.0.1:6399"
];


pub const ROUTER_LOG_FILE: &str = "./src/logs/graphic_interface_router.log";
