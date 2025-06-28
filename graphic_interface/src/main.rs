use std::sync::mpsc;
use graphic_interface::user_login_view::UsernameApp;
use graphic_interface::menu_view::MainApp;

fn main() -> Result<(), eframe::Error> {
    
    let (tx, rx) = mpsc::channel();
    let app = UsernameApp::new(tx);

    eframe::run_native(
        "Login",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(app))),
    )?;

    if let Ok(username) = rx.recv() {
        println!("Usuario confirmado: {}", username);
        let options = eframe::NativeOptions::default();
        eframe::run_native(
            "Menu App",
            options,
            Box::new(|_cc| Ok(Box::new(MainApp::new(username)))),
        )?;
    };
    
    Ok(())
}


