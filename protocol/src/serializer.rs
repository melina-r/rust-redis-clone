pub struct Serializer;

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

    pub fn serialize_bulk_strings_array(&self, elements: &[String]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(format!("*{}\r\n", elements.len()).as_bytes());
        for el in elements {
            buf.extend_from_slice(&self.serialize_bulk_string(el));
        }
        buf
    }

    pub fn serialize_integer(&self, i: i64) -> String {
        format!(":{}\r\n", i)
    }
}
