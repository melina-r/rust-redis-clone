//use std::str;
use crate::errors::ParserError;
use crate::resp_value::RespValue;

pub struct Parser {

}

impl Default for Parser{
    fn default() -> Self {
        Self::new()
    }
}


impl Parser {
    pub fn new() -> Parser {
        Parser {}
    }


    pub fn parse(
        &mut self,
        input: &[u8]
    ) -> Result<(RespValue, usize), ParserError> {

        let (data, cant_used) = match *input.first().ok_or(ParserError::Incomplete)? {
            b'*' => self.parse_array(&input[1..]),
            b'$' => self.parse_bulk(&input[1..]),//.map(|(s, _bytes_used)| (vec![s], _bytes_used)),
            b':' => self.parse_integer(&input[1..]),
            b'+' => self.parse_simple_string(&input[1..]),
            b'-' => self.parse_simple_error(&input[5..]),
            _   => return Err(ParserError::InvalidCommand),
        }?;

        Ok((data, cant_used + 1))

    }

    fn parse_bulk(
        &mut self,
        input: &[u8]
    ) -> Result<(RespValue, usize), ParserError> {
        //usize es la cantidad de bytes o caracteres del input que se consumieron
        let _db_to_bulk_str = String::from_utf8_lossy(input).into_owned();
        //print!("input que llega a parse bulk: {}", db_to_bulk_str);

        
        //buscamos el CLRF que cierra la longitud del bulk string
        let (len, len_bytes_used) = self.find_length(input)?;
        
        //caso de null bulk ($-1)
        if len == usize::MAX {
            return Ok((RespValue::BulkString(None), len_bytes_used));
        }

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

        Ok((RespValue::BulkString(Some(data)), cant_used))
            
    }

    /* fn parse_int(

    ) -> Result<(Vec<String>, usize), ParserError> {

    }, */

    fn parse_array(
        &mut self,
        input: &[u8]
    ) -> Result<(RespValue, usize), ParserError> {
        let (len, len_bytes_used) = self.find_length(input)?;

        //array nulo (*-1)
        if len == usize::MAX {
            return Ok((RespValue::Array(None), len_bytes_used));
        }

        let mut data = Vec::with_capacity(len);
        let mut cant_used = len_bytes_used;

        for _ in 0..len { //deberemos hacer len iteraciones, ya que serían len elementos
            let first_byte = match input.get(cant_used) {
                Some(b) => *b,
                None    => return Err(ParserError::Incomplete),
            };

            let (val, used) = match first_byte {
                b'+' => self.parse_simple_string(&input[cant_used + 1..]),
                b'-' => self.parse_simple_error(&input[cant_used + 1..]),
                b':' => self.parse_integer(&input[cant_used + 1..]),
                b'$' => self.parse_bulk(&input[cant_used + 1..]),
                b'*' => self.parse_array(&input[cant_used + 1..]),
                _    => return Err(ParserError::InvalidType),
            }?;
            cant_used += 1 + used;
            data.push(val);

        }

        Ok((RespValue::Array(Some(data)), cant_used))

    }

    fn parse_simple_string(
        &mut self,
        input: &[u8]
    ) -> Result<(RespValue, usize), ParserError> {
        let mut i = 0;
        while i + 1 < input.len() && !(input[i] == b'\r' && input[i + 1] == b'\n') { 
            i += 1; 
        }

        if i + 1 >= input.len() { return Err(ParserError::Incomplete); }

        let string = std::str::from_utf8(&input[..i])
            .map_err(|_| ParserError::BadLength)?
            .to_owned();

        Ok((RespValue::SimpleString(string), i + 2))
    }

    fn parse_simple_error(
        &mut self,
        input: &[u8]
    ) -> Result<(RespValue, usize), ParserError> {
        let mut i = 0;
        while i + 1 < input.len() && !(input[i] == b'\r' && input[i + 1] == b'\n') { 
            i += 1; 
        }

        if i + 1 >= input.len() { return Err(ParserError::Incomplete); }

        let string = std::str::from_utf8(&input[..i])
            .map_err(|_| ParserError::BadLength)?
            .to_owned();

        Ok((RespValue::Error(string), i + 2))
    }       
    fn parse_integer(
        &mut self,
        input: &[u8]
    ) -> Result<(RespValue, usize), ParserError> {
        let mut i = 0;
        while i + 1 < input.len() && !(input[i] == b'\r' && input[i + 1] == b'\n') { 
            i += 1; 
        }

        if i + 1 >= input.len() { return Err(ParserError::Incomplete); }

        let num = std::str::from_utf8(&input[..i])
            .map_err(|_| ParserError::BadLength)?
            .parse::<i64>()
            .map_err(|_| ParserError::BadLength)?;

        Ok((RespValue::Integer(num), i + 2))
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
        
        let cant_used = i + 2; //por los bytes del \r y el \n
        if len_str == "-1" {
            return Ok((usize::MAX, cant_used));
        }

        let len = match len_str.parse::<usize>() {
            Ok(n)  => n,
            Err(_) => return Err(ParserError::BadLength),
        };


        Ok((len, cant_used))
    }



}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn bulk_ok() {
        let mut parser = Parser::new();
        let raw = b"$5\r\nhello\r\n";
        let (data, used) = parser.parse(&raw[..]).expect("No parseo correctamente");

        match data {
            RespValue::BulkString(Some(val)) => assert_eq!(val, "hello"),
            _ => panic!("Expecting BulkString(Some)")
        }

        assert_eq!(used, raw.len());            // consumió todos los bytes
    }

    #[test]
    fn array_ok() {
        let mut parser = Parser::new();


        let raw = b"*3\r\n$3\r\nSET\r\n$3\r\nkey\r\n$5\r\nvalue\r\n";

        //hacemos [1..] ya que parse_array no recibe el *
        let (data, used) = parser.parse(&raw[..]).expect("No parseo correctamente");

        match data {
            RespValue::Array(Some(items)) => {
                assert!(matches!(items[0], RespValue::BulkString(Some(ref s)) if s == "SET"));
                assert!(matches!(items[1], RespValue::BulkString(Some(ref s)) if s == "key"));
                assert!(matches!(items[2], RespValue::BulkString(Some(ref s)) if s == "value"));
            },
            _ => panic!("Expecting Array(Some)")
        }

        assert_eq!(used, raw.len());        // -1 porque quitamos el '*'
    }

    #[test]
    fn integer_ok() {
        let mut parser = Parser::new();


        let raw = b":3\r\n";

        //hacemos [1..] ya que parse_array no recibe el *
        let (data, used) = parser.parse(&raw[..]).expect("No parseo correctamente");

        match data {
            RespValue::Integer(val) => {
                assert_eq!(val, 3);
            },
            _ => panic!("Expecting Integer")
        }

        assert_eq!(used, raw.len());
    }

    #[test]
    fn simple_string_ok() {
        let mut parser = Parser::new();


        let raw = b"+OK\r\n";

        //hacemos [1..] ya que parse_array no recibe el *
        let (data, used) = parser.parse(&raw[..]).expect("No parseo correctamente");

        match data {
            RespValue::SimpleString(val) => {
                assert_eq!(val, "OK");
            },
            _ => panic!("Expecting Integer")
        }

        assert_eq!(used, raw.len());
    }
}
