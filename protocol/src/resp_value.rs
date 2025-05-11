use std::fmt;
#[derive(Debug, PartialEq)]

pub enum RespValue {
    SimpleString(String),            // +OK\r\n
    Error(String),                   // -ERR ...
    Integer(i64),                    // :4\r\n
    BulkString(Option<String>),     // $4\r\nhola\r\n  o  $-1\r\n
    Array(Option<Vec<RespValue>>),   // *3\r\n … o *-1\r\n
}