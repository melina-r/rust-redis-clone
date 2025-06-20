use std::collections::HashMap;

type CellKey = (usize, usize); // (row, column)

#[derive(Default, Clone)]
struct Cell {
    value: String,
    // futuro: fórmula, tipo de dato, estilo, etc.
}

#[derive(Default)]
struct Spreadsheet {
    cells: HashMap<CellKey, Cell>,
    rows: usize,
    cols: usize,
}

use eframe::egui;

pub struct SpreadsheetApp {
    sheet: Spreadsheet,
}

impl Default for SpreadsheetApp {
    fn default() -> Self {
        let mut sheet = Spreadsheet::default();
        sheet.rows = 20;
        sheet.cols = 10;
        Self { sheet }
    }
}

impl eframe::App for SpreadsheetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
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

                        // filas
                        for row in 0..self.sheet.rows {
                            ui.label(format!("{}", row + 1));
                            for col in 0..self.sheet.cols {
                                let key = (row, col);
                                let cell = self
                                    .sheet
                                    .cells
                                    .entry(key)
                                    .or_insert_with(Default::default);
                                ui.add(
                                    egui::TextEdit::singleline(&mut cell.value)
                                        .desired_width(60.0),
                                );
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    }
}