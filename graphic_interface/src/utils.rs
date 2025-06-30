use eframe::egui::{self, Ui};
use protocol::{parser::Parser, resp_value::RespValue};

pub fn add_light_nigh_view_button(ctx: &egui::Context, ui: &mut Ui){
    if ui.add(egui::Button::new(egui::RichText::new("🌓 Cambiar modo").size(18.0)).min_size(egui::vec2(140.0, 30.0))).clicked() {
        let is_dark = ctx.style().visuals.dark_mode;
        if is_dark {
            ctx.set_visuals(egui::Visuals::light());
        } else {
            ctx.set_visuals(egui::Visuals::dark());
        }
    }
}

pub fn parse_messsage(msg: RespValue) -> Option<Vec<String>>{
        let mut vec_msg: Vec<String> = Vec::new();
        if let RespValue::Array(data) = msg{
            match data{
                Some(vec) => for element in vec{
                    if let RespValue::BulkString(Some(val)) = element{
                        vec_msg.push(val)
                    }
                },
                None => return None,
            }
        }        
        Some(vec_msg)
    }