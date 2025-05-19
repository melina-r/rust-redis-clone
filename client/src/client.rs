use std::{io::{Read, Write}, net::{Shutdown, TcpStream}, thread};

use protocol::{errors::ParserError, parser::Parser, resp_value::RespValue, serializer::Serializer};


const SERVER_ADDR: &str = "127.0.0.1:7882";


pub struct Client {
    pub stream: TcpStream,
    serializer: Serializer
}

pub enum ClientError {
    SocketReadError,
    ParserError(ParserError)
}

impl Client {
    pub fn new() -> Option<Client> {
        let stream = match TcpStream::connect(SERVER_ADDR) {
            Ok(value) => {
                value
            },
            Err(e) => {
                println!("Failed to connect: {}", e);
                return None;
            }
        };

        let serializer = Serializer::new();

        println!("Successfully connected to server in port 7881");
        Some(Client{ stream, serializer })
    }

    pub fn end_conection(&self) {
        match self.stream.shutdown(std::net::Shutdown::Both) {
            Ok(_) => {
                println!("Conexión cerrada exitosamente.")
            },
            Err(_) => {
                println!("Error al cerrar la conexión.")
            }
        }
    }

    pub fn send_message(&mut self, buffer: &str) -> Result<(), std::io::Error> {
        //self.stream.write_all(buffer.as_bytes())?;
        println!("enviando comando al servidor...");
        //TODO: esto separa por espacios, pero habria que ver que hacer en caso de que se tenga que mandar justamente algo con espacios
        let data: Vec<String> =self.split_buffer(buffer);
        let req_bytes = self.serializer.serialize_bulk_strings_array(&data);

        //let to_send = buffer.replace("\\r\\n", "\r\n");
        self.stream.write_all(&req_bytes)?;
        Ok(())
    }

    fn split_buffer(&self, buffer: &str) -> Vec<String>{
        let args = String::from(buffer);
        let mut vec_args: Vec<String> = Vec::new();
        let args_as_chars: Vec<char> = args.chars().collect();
        let mut reading_quoted_value = false;
        let mut reading_arg = false;
        let mut iter = 0;
        for char in args_as_chars {
            match !char.is_whitespace() || reading_quoted_value {
                true => {
                    if !reading_arg {
                        reading_arg = true;
                        let new_word = String::new();
                        vec_args.push(new_word);
                        iter += 1;
                    }
                    if char == '"' {
                        reading_quoted_value = !reading_quoted_value;
                    }else{
                        vec_args[iter - 1].push(char);
                    }
                }
                false => {
                    reading_arg = false;
                }
            }
        }
        vec_args
    }
    

    pub fn get_response(stream: &mut TcpStream) -> String {
        let mut data = [0; 1024]; 
        match stream.read(&mut data) {

            Ok(value) => {

                if value == 0 {
                    return String::new();
                }

                let mut parser = Parser::new();

                println!("read() devolvió value = {}", value);
                println!("Pre-parse: {:?}", String::from_utf8_lossy(&data[..value]));
                let parsed_response = parser.parse(&data[..value]);
                
                match parsed_response {
                    Ok((resp_val, _)) => Client::format_resp_value(resp_val),
                    Err(e) => format!("-ERR {}\r\n", e)
                }
                //String::from_utf8_lossy(&data[..value]).to_string()
            },
            Err(_) => {
                println!("Hubo un error al leer del socket.");
                String::new()
            }
        }
    }

    pub fn get_response_resp_value(stream: &mut TcpStream) -> Result<Option<RespValue>, ClientError> {
        let mut data = [0; 1024]; 
        match stream.read(&mut data) {

            Ok(value) => {

                if value == 0 {
                    return Ok(None);
                }

                let mut parser = Parser::new();

                println!("read() devolvió value = {}", value);
                println!("Pre-parse: {:?}", String::from_utf8_lossy(&data[..value]));
                let parsed_response = parser.parse(&data[..value]);
                
                match parsed_response {
                    Ok((resp_val, _)) => Ok(Some(resp_val)),
                    Err(e) => Err(ClientError::ParserError(e))
                }
            },
            Err(_) => {
                println!("Hubo un error al leer del socket.");
                Err(ClientError::SocketReadError)
            }
        }
    }

    fn format_resp_value(result: RespValue) -> String{
        match result {
            RespValue::Integer(n)        => format!("(integer) {}\r\n", n),
            RespValue::SimpleString(s)   => format!("{}\r\n", s),
            RespValue::Error(msg)        => format!("(error) {}\r\n", msg),
            RespValue::BulkString(Some(s)) => format!("\"{}\"\r\n", s),
            RespValue::BulkString(None)    => "(nil)\r\n".to_string(),
            RespValue::Array(Some(items)) => Client::format_array(items),
            RespValue::Array(None)         => "(nil)\r\n".to_string(),
        }
    }

    fn format_array(array: Vec<RespValue>) -> String{        
        let mut formatted = "".to_string();
        for (index, item) in array.into_iter().enumerate() {
            let formatted_item = format!("{}) {}", index + 1, Client::format_resp_value(item));
            formatted.push_str(&formatted_item);
        }

        formatted
    }


    pub fn read_responses(&self) {
        let mut stream = match self.stream.try_clone() {
            Ok(tcp) => tcp,
            Err(_) => return,
        };

        thread::spawn(move || {
            let mut response = Client::get_response(&mut stream);
            while !response.is_empty() {
                println!("{}", response);
                response = Client::get_response(&mut stream);
            }
            let _ = stream.shutdown(Shutdown::Both);
        });
    }
}

