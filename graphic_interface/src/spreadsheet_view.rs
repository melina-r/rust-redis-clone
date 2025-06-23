use std::{collections::HashMap, sync::mpsc::Receiver};
use diff::diff::*;
use eframe::egui;
use microservice::redis_router::RedisRouter;
use protocol::{parser::Parser, resp_value::RespValue};
type CellKey = (usize, usize);

#[derive(Default, Clone)]
struct Cell {
    value: String,
}

impl Cell {
    pub fn new(value: String) -> Self{
        Self{value}
    }
}

#[derive(Default)]
struct Spreadsheet {
    pub cells: HashMap<CellKey, Cell>,
    rows: usize,
    cols: usize,
}
pub struct SpreadsheetApp {
    response_receiver: Receiver<String>,
    last_response: String,
    sheet: Spreadsheet,
    diff_text: String,
    router: RedisRouter,
    document_name: String,
    user: String,
}


impl SpreadsheetApp {
    pub fn new(user: String, name: String) -> Self{
        let mut router = RedisRouter::new().unwrap();
        let _ = router.subscribe_to_channel_without_response(&name);
        let message = format!("join|{}", user);
        router.publish_to_channel_without_response(&name, &message).unwrap();
        let receiver = router.start_reading_responses();
        let sheet = Spreadsheet { rows: 20, cols: 10, ..Default::default()}; 
        Self {
            response_receiver: receiver,
            last_response: String::new(),
            sheet,
            diff_text: String::new(),
            user,
            document_name: name.clone(),
            router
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
                    if let RespValue::BulkString(Some(val)) = element{
                        vec_msg.push(val) 
                    }
                },
                None => return None,
            }
        }        
        Some(vec_msg)
    }

    fn apply_diff(&mut self, message: Vec<String>) -> Option<()>{
        let instruction: &String = message.get(2)?;
        let instruction_vec = instruction.splitn(3, '|').collect::<Vec<&str>>();
        match instruction_vec[0]{
            "update" => if instruction_vec[1] != self.user{
                let (key,diff_ops) = self.parse_update_content(instruction_vec[2].to_string());
                if let Some(cell) = self.sheet.cells.get_mut(&key) { cell.value = apply_diff_ops_lcs(cell.value.as_str(), &diff_ops) }
            },
            "accept_join" => self.sheet.cells = self.parse_complete_sheet(instruction_vec[2].to_string()),
            &_ => return None,
        }

        Some(())
    }

    fn parse_update_content(&self, message: String) -> ((usize,usize), Vec<DiffOp>){
        let message = message[1..message.len() - 1].to_string();
        let mut parts = message.splitn(2, '|');
        let key_part = parts.next().unwrap();
        let diff_part = parts.next().unwrap().to_string();
        let mut keys = key_part.splitn(2, ':');
        
        let row = keys.next().unwrap().parse::<usize>().ok().unwrap();
        let col = keys.next().unwrap().parse::<usize>().ok().unwrap();

        let diff_ops = parse_string_to_vec_diff_ops(&diff_part);

        ((row, col), diff_ops)
    }  

    fn parse_complete_sheet(&self, mut message:String) -> HashMap<CellKey, Cell>{
        let mut resultado = Vec::new();

    while !message.is_empty() {
        // Buscar separador entre celda y contenido: ",<"
        if let Some(pos) = message.find(",<") {
            let celda = message[..pos].to_string();
            message = message.split_off(pos + 2); // +2 para quitar ",<"

            // Buscar cierrkeyse del contenido: ">,"
            if let Some(end_pos) = message.find(">,") {
                let contenido = message[..end_pos].to_string();
                message = message.split_off(end_pos + 2); // +2 para quitar ">,"
                resultado.push((celda, contenido));
            } else {
                // Si no hay cierre ">,", toma lo que queda hasta el final
                let contenido = message.trim_end_matches('>').to_string();
                resultado.push((celda, contenido));
                break;
            }
        } else {
            // No queda más estructura válida
            break;
        }
    }
    let mut cell_map: HashMap<CellKey, Cell>  = HashMap::new();

    for (celda, contenido) in resultado {
        let mut keys = celda.splitn(2, ':');
        let row = keys.next().unwrap().parse::<usize>().ok().unwrap();
        let col = keys.next().unwrap().parse::<usize>().ok().unwrap();

        let cell = Cell::new(contenido);

        cell_map.insert((row,col),cell);
    }

    cell_map
}
}

impl eframe::App for SpreadsheetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.response_receiver.try_recv() {
            if let Some(value) = self.parse_messsage(msg.clone()) {self.apply_diff(value);}
            self.last_response = msg;
        }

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
            ui.heading("Hoja de cálculo simple");
            ui.separator();

            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                egui::Grid::new("spreadsheet_grid")
                    .striped(true)
                    .spacing(egui::vec2(4.0, 4.0))
                    .show(ui, |ui| {
                        // encabezado de columnas
                        ui.label("");
                        for col in 0..self.sheet.cols {
                            ui.label(format!("{}", (b'A' + col as u8) as char));
                        }
                        ui.end_row();

                        // filasread_
                        for row in 0..self.sheet.rows {
                            ui.label(format!("{}", row + 1));
                            for col in 0..self.sheet.cols {
                                let key = (row, col);
                                let cell = self
                                    .sheet
                                    .cells
                                    .entry(key)
                                    .or_default();
                                let old_value = cell.value.clone();
                                let response = ui.add(
                                    egui::TextEdit::singleline(&mut cell.value)
                                        .desired_width(60.0),
                                );
                                if response.changed(){
                                    let vec_diff = lcs_diff(&old_value, &cell.value);
                                    self.diff_text = parse_vec_diff_ops_to_string(&vec_diff);
                                    let cell_position = format!("{}:{}", key.0, key.1);
                                    self.router.publish_to_channel_without_response(
                                        &self.document_name,
                                        &format!("update|{}|<{}|{}>", self.user, cell_position, self.diff_text),
                                    ).unwrap();
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    }
}