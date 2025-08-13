use graphic_interface::menu_view::MainApp;
use graphic_interface::user_login_view::UsernameApp;
use std::sync::mpsc;

fn main() -> Result<(), eframe::Error> {
    let (tx, rx) = mpsc::channel();
    let app = match UsernameApp::new(tx) {
        Ok(user_app) => user_app,
        Err(e) => {
            e.print();
            return Ok(());
        }
    };

    eframe::run_native(
        "Login",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    if let Ok(username) = rx.recv() {
        println!("Usuario confirmado: {}", username);
        let options = eframe::NativeOptions::default();
        let menu_app = match MainApp::new(username) {
            Ok(menu) => menu,
            Err(e) => {
                e.print();
                return Ok(());
            }
        };
        eframe::run_native("Menu App", options, Box::new(|_cc| Ok(Box::new(menu_app))))?;
    };

    Ok(())
}
