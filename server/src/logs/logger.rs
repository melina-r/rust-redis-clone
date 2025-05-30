use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::mpsc::{channel, Receiver, Sender};

pub struct Logger {
    file: BufWriter<File>,
    tx_channel: Sender<Vec<u8>>, 
    rx_channel: Receiver<Vec<u8>>,
}

impl Logger {
    pub fn new(path: &str) -> Option<Logger> {
        let file = match File::open(path) {
            Ok(f) => f,
            Err(_) => return None
        };
        let reader = BufWriter::new(file);    

        let (tx, rx) = channel();
        
        Some( Logger { file: reader, tx_channel: tx, rx_channel: rx })
    }

    pub fn get_log_channel(self) -> Sender<Vec<u8>> {
        self.tx_channel.clone()
    }

    pub fn save_logs(mut self) {
        std::thread::spawn(move || {
            while let Ok(msg) = self.rx_channel.recv() {
                let _ = self.file.write_all(&msg);
            }
        });
    }
}