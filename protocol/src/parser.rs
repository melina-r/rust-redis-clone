//use std::str;
use crate::errors::ParserError;

pub struct Parser {

}


impl Parser {
    pub fn new() -> Parser {
        Parser {}
    }


    pub fn parse(
        &mut self,
        input: &[u8]
    ) -> Result<(Vec<String>, usize), ParserError> {

        match *input.get(0).ok_or(ParserError::Incomplete)? {
            b'*' => self.parse_array(&input[1..]),
            b'$' => self.parse_bulk(&input[1..]).map(|(s, _bytes_used)| (vec![s], _bytes_used)),
            _   => return Err(ParserError::InvalidCommand),
        }

        

    }

    fn parse_bulk(
        &mut self,
        input: &[u8]
    ) -> Result<(String, usize), ParserError> {
        //usize es la cantidad de bytes o caracteres del input que se consumieron
        let db_to_bulk_str = String::from_utf8_lossy(&input).into_owned();
        print!("input que llega a parse bulk: {}", db_to_bulk_str);

        //buscamos el CLRF que cierra la longitud del bulk string
        let (len, len_bytes_used) = self.find_length(input)?;

        let start = len_bytes_used;
        let end = start + len;
        if end + 2 > input.len() { //porque al final deberia haber un \r\n
            return Err(ParserError::Incomplete);
        }
        if &input[end..end + 2] != b"\r\n" {
            return Err(ParserError::Incomplete);
        }

        let data = String::from_utf8_lossy(&input[start..end]).into_owned();
        let cant_used = end + 2;                  

        Ok((data, cant_used))
            
    }

    fn parse_array(
        &mut self,
        input: &[u8]
    ) -> Result<(Vec<String>, usize), ParserError> {
        let (len, len_bytes_used) = self.find_length(input)?;
        let mut data = Vec::with_capacity(len);
        let mut cant_used = len_bytes_used;

        for _ in 0..len { //deberemos hacer len iteraciones, ya que serían len elementos
            let first_byte = match input.get(cant_used) {
                Some(b) => *b,
                None    => return Err(ParserError::Incomplete),
            };
            match first_byte {
                b'$' => {
                    let (result, used) = self.parse_bulk(&input[cant_used + 1..])?;
                    cant_used += 1 + used;
                    data.push(result);
                },
                _ => return Err(ParserError::InvalidType),
            }
        }

        Ok((data, cant_used))

    }



    fn find_length(
        &mut self,
        input: &[u8]
    ) -> Result<(usize, usize), ParserError> {
        //buscamos el CLRF que cierra la longitud del bulk string
        let mut i = 0;
        while i + 1 < input.len() && !(input[i] == b'\r' && input[i + 1] == b'\n') { 
            i += 1; 
        }
        if i + 1 >= input.len() { return Err(ParserError::Incomplete); }

        //extrae la length
        let len_str = match std::str::from_utf8(&input[..i]) {
            Ok(s)  => s,
            Err(_) => return Err(ParserError::BadLength),
        };

        //la parsea a usize, que tiraria error si el valor es por ejemplo un string
        let len = match len_str.parse::<usize>() {
            Ok(n)  => n,
            Err(_) => return Err(ParserError::BadLength),
        };

        let mut cant_used = i + 2; //por los bytes del \r y el \n

        Ok((len, cant_used))
    }



}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn bulk_ok() {
        let mut parser = Parser::new();
        let raw = b"5\r\nhello\r\n";
        let (data, used) = parser.parse_bulk(&raw[..]).expect("No parseo correctamente");

        assert_eq!(data, "hello");              // contenido correcto
        assert_eq!(used, raw.len());            // consumió todos los bytes
    }

    #[test]
    fn array_ok() {
        let mut parser = Parser::new();


        let raw = b"*3\r\n$3\r\nSET\r\n$3\r\nkey\r\n$5\r\nvalue\r\n";

        //hacemos [1..] ya que parse_array no recibe el *
        let (data, used) = parser.parse_array(&raw[1..]).expect("No parseo correctamente");

        assert_eq!(parts, ["SET", "key", "value"]);
        assert_eq!(used, raw.len() - 1);        // -1 porque quitamos el '*'
    }
}
