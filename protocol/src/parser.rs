use std::str;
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
    ) -> Result<Vec<String>, ParserError> {

        match input.get(0)? {
            b'*' => parse_array(&input[1..]),
            b'$' => parse_bulk(&input[1..]),
            ch   => return ParseError::InvalidCommand,
        }

        

    }

    fn parse_bulk(
        &mut self,
        input: &[u8]
    ) -> Result<(String, usize), Error> {
        //usize es la cantidad de bytes o caracteres del input que se consumieron


        //buscamos el CLRF que cierra la longitud del bulk string
        let (len, len_bytes_used) = find_length(input)?;

        let start = len_bytes_used;
        let end = start + len;
        if end + 2 > input.len() { //porque al final deberia haber un \r\n
            return Err(ParserError::Incomplete);
        }
        if &input[end..end + 2] != b"\r\n" {
            return Err(ParserError::Incomplete);
        }

        let data = String::from_utf8_lossy(&input[start..end]).into_owned();;  
        let cant_used = end + 2;                  

        Ok((data, cant_used))
            
    }

    fn parse_array(
        &mut self,
        input: &str
    ) -> Result<Vec<str>, Error> {

        let (len, len_bytes_used) = find_length(input)?;

        while true {



        }

    }



    fn find_length(input: &[u8]) -> Result<(usize, usize), ParserError> {
        //buscamos el CLRF que cierra la longitud del bulk string
        let mut i = 0;
        while i + 1 < input.len() && !(input[i] == b'\r' && input[i + 1] == b'\n') { 
            i += 1; 
        }
        if i + 1 >= input.len() { return Err(ParseError::Incomplete); }

        let len_str = match std::str::from_utf8(&input[..i]) {
            Ok(s)  => s,
            Err(_) => return Err(ParserError::BadLength),
        };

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
    fn test_to_do() {
        //TODO:
    }
}
