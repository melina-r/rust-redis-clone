pub struct Serializer;

impl Default for Serializer {
        fn default() -> Self {
            Self::new()
        }
    }

impl Serializer {
    pub fn new() -> Serializer {
        Serializer
    }

    pub fn serialize_error(&self, msg: &str) -> Vec<u8> {
        format!("-ERR {}\r\n", msg).into_bytes()
    }

    pub fn serialize_simple_string(&self, msg: &str) -> Vec<u8> {
        format!("+{}\r\n", msg).into_bytes()
    }

    pub fn serialize_bulk_string(&self, data: &str) -> Vec<u8> {
        let prefix = format!("${}\r\n", data.len());
        let total_capacity = prefix.len() + data.len() + 2; // +2 para el "\r\n" final
        let mut buf = Vec::with_capacity(total_capacity);
        buf.extend_from_slice(prefix.as_bytes()); //escribo la longitud
        buf.extend_from_slice(data.as_bytes()); //escribo la data
        buf.extend_from_slice(b"\r\n"); //cierro el mensaje
        buf
    }

    pub fn serialize_integer_from_usize(&self, data: &usize) -> Vec<u8> {
        format!(":{}\r\n", data).into_bytes()
    }

    pub fn serialize_integer_from_i16(&self, data: &i16) -> Vec<u8> {
        format!(":{}\r\n", data).into_bytes()
    }
     
    pub fn serialize_integer_from_i64(&self, data: &i64) -> Vec<u8> {
        format!(":{}\r\n", data).into_bytes()
    }

    pub fn serialize_bulk_strings_array(&self, elements: &[String]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(format!("*{}\r\n", elements.len()).as_bytes());
        for el in elements {
            if *el == "$-1\r\n"{
                buf.extend_from_slice(el.as_bytes());
            }else{
            buf.extend_from_slice(&self.serialize_bulk_string(el));
            }        }
        buf
    }

    pub fn serialize_bulk_strings_array_with_references(&self, elements: &[&String]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(format!("*{}\r\n", elements.len()).as_bytes());
        for el in elements {
            if *el == "$-1\r\n"{
                buf.extend_from_slice(el.as_bytes());
            }else{
            buf.extend_from_slice(&self.serialize_bulk_string(el));
            }
        }
        buf
    }

    pub fn serialize_null_array_value(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"*-1\r\n");
        buf
    }
    
    pub fn serialize_null_bulk_string_value(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"$-1\r\n");
        buf
    }
}

