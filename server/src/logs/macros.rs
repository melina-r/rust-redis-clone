// MACROS PARA FACILITAR EL LOGGING
// Estos macros permiten enviar mensajes de log a través del canal del logger
// usando el format.

// EJ: log_info!(logger, "Nos conectamos al nodo con addr: {}", addr);
// #[macro_export]
// macro_rules! log_info {
//     ($sender:expr, $($arg:tt)*) => {
//         Logger::info($sender, format_args!($($arg)*));
//     };
// }

#[macro_export]
macro_rules! log_info {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[INFO] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}

#[macro_export]
macro_rules! log_error {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[ERROR] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}

#[macro_export]
macro_rules! log_warning {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[WARN] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}

#[macro_export]
macro_rules! log_debug {
    ($logger:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        let msg = format!("[DEBUG] {}", format!($fmt $(, $arg)*));
        if let Err(e) = $logger.send(msg.into_bytes()) {
            eprintln!("Error enviando log: {}", e);
        }
    }};
}