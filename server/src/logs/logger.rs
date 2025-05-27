use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::mpsc::{channel, Receiver, Sender};

pub struct Logger {
    file: BufWriter<File>,
    tx_channel: Sender<String>, 
    rx_channel: Receiver<String>,
}

impl Logger {
    pub fn new(path: String) -> Option<Logger> {
        let file = match File::open(path) {
            Ok(f) => f,
            Err(_) => return None
        };
        let reader = BufWriter::new(file);    

        let (tx, rx) = channel();
        
        Some( Logger { file: reader, tx_channel: tx, rx_channel: rx })
    }

    pub fn get_log_channel(self) -> Sender<String> {
        self.tx_channel.clone()
    }

    pub fn save_logs(mut self) {
        std::thread::spawn(move || {
            while let Ok(msg) = self.rx_channel.recv() {
                let _ = self.file.write_all(msg.as_bytes());
            }
        });
    }
}