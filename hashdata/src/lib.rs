use std::collections::{HashSet, VecDeque};

#[derive(Debug, PartialEq)]
pub enum HashData {
    Text(String),
    List(VecDeque<String>),
    Set(HashSet<String>),
}
