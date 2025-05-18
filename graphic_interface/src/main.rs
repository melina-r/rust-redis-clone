use eframe::egui;
use graphic_interface::egui_client_document::EguiClientDocument;
use graphic_interface::egui_client_commands::EguiClientCommand;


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
                        Box::new(|_cc| Ok(Box::new(EguiClientCommand::new()))));},   
        "channels" => {let _ = eframe::run_native(
                        " Do what you have to", 
                        native_options.clone(), 
                        Box::new(|_cc| Ok(Box::new(EguiClientDocument::new()))));},   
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
   fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame){
       egui::CentralPanel::default().show(ctx, |ui| {

        let mut style = (*ctx.style()).clone();
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(24.0, egui::FontFamily::Proportional), 
        );
        ctx.set_style(style);

           ui.vertical_centered(|ui| {
                        ui.add_space(20.0);


            ui.heading("Choose if you want to interact with commands or with Pub/Sub");

            let button_size = egui::vec2(200.0, 100.0); // ancho x alto

            // Espacio entre botones
            ui.add_space(20.0);

            if ui.add_sized(button_size, egui::Button::new("Commands")).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                (self.value).push_str("comandos");
            }

            ui.add_space(10.0);

            if ui.add_sized(button_size, egui::Button::new("Pub/Sub")).clicked() {
                (self.value).push_str("channels");
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            });
       });
   }
}