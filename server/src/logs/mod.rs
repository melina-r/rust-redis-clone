
pub mod logger;
pub mod macros;

macro_rules! log_info {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[INFO] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}
pub(crate) use log_info;

macro_rules! log_error {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[ERROR] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}
pub(crate) use log_error;

macro_rules! log_warning {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[WARN] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}
pub(crate) use log_warning;

macro_rules! log_debug {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[DEBUG] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}
pub(crate) use log_debug;
