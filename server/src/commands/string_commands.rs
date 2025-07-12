pub mod string {
    use std::collections::HashMap;

    use protocol::serializer::Serializer;

    use crate::commands::errors::CommandError;
    use hashdata::HashData;

    //It searchs in the hashslots for a key value, and if key exists and it's value has type HashData::List it returns the value inside
    //HashData::List wrapped in a Result.
    fn search_in_slot<'a>(
        hashslots: &'a mut HashMap<String, HashData>,
        key: &String,
    ) -> Result<&'a mut String, CommandError> {
        match hashslots.get_mut(key) {
            Some(value) => match value {
                HashData::Set(_) => Err(CommandError::InvalidType),
                HashData::List(_) => Err(CommandError::InvalidType),
                HashData::Text(string_val) => Ok(string_val),
            },
            None => Err(CommandError::NoValueAssociated),
        }
    }

    fn search_in_slot_non_mutable<'a>(
        hashslots: &'a HashMap<String, HashData>,
        key: &String,
    ) -> Result<&'a String, CommandError> {
        match hashslots.get(key) {
            Some(value) => match value {
                HashData::Set(_) => Err(CommandError::InvalidType),
                HashData::List(_) => Err(CommandError::InvalidType),
                HashData::Text(string_val) => Ok(string_val),
            },
            None => Err(CommandError::NoValueAssociated),
        }
    }

    pub fn append(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = args.remove(0);
        let mut exists = true;
        let mut new_string = String::new();
        let mut string = &mut new_string;
        match search_in_slot(hashslots, &key) {
            Ok(string_val) => string = string_val,
            Err(e) => match e {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => exists = false,
            },
        };

        string.push_str(&args[0]);
        let string_len = string.len();
        if !exists {
            hashslots.insert(key, HashData::Text(new_string));
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_integer_from_usize(&string_len))
    }

    pub fn get(
        hashslots: &mut HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        match search_in_slot(hashslots, &args[0]) {
            Ok(string_val) => Ok(serializer.serialize_bulk_string(string_val)),
            Err(e) => match e {
                CommandError::InvalidType => Err(CommandError::InvalidType),
                _ => Ok(serializer.serialize_null_bulk_string_value()),
            },
        }
    }

    pub fn getdel(
        hashslots: &mut HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        let value_to_return = match search_in_slot(hashslots, &args[0]) {
            Ok(string_val) => serializer.serialize_bulk_string(string_val),
            Err(_) => return Ok(serializer.serialize_null_bulk_string_value()),
        };

        hashslots.remove(&args[0]);

        Ok(value_to_return)
    }

    pub fn getrange(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 3 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let (key, start, end) = (args.remove(0), args.remove(0), args.remove(0));
        let mut start = match start.parse::<i32>() {
            Ok(result) => result,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };
        let mut end = match end.parse::<i32>() {
            Ok(result) => result,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };

        let serializer = Serializer::new();
        let string = match search_in_slot(hashslots, &key) {
            Ok(string_val) => string_val,
            Err(_) => return Ok(serializer.serialize_bulk_string("")),
        };
        let string_len: i32 = string.len().try_into().unwrap_or(0);

        if start < 0 {
            start += string_len;
            if start < 0 {
                start = 0;
            }
        };

        match end < 0 {
            true => end += string_len,
            false => {
                if end >= string_len {
                    end = string_len - 1;
                }
            }
        };
        let serializer = Serializer::new();
        if (start > end) || (start < 0 && end < 0) || (start > (string_len - 1)) {
            Ok(serializer.serialize_bulk_string(""))
        } else {
            let start = <i32 as TryInto<usize>>::try_into(start).unwrap_or(0);
            let end = <i32 as TryInto<usize>>::try_into(end).unwrap_or(0);
            match string.get(start..(end + 1)) {
                Some(val) => Ok(serializer.serialize_bulk_string(val)),
                None => Ok(serializer.serialize_bulk_string("")),
            }
        }
    }

    pub fn getset(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let (key, value) = (args.remove(0), args.remove(0));
        let serializer = Serializer::new();
        let string_deleted = match search_in_slot(hashslots, &key) {
            Ok(string_val) => serializer.serialize_bulk_string(string_val),
            Err(e) => match e {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => serializer.serialize_null_bulk_string_value(),
            },
        };

        hashslots.insert(key, HashData::Text(value));

        Ok(string_deleted)
    }

    pub fn set(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let (key, value) = (args.remove(0), args.remove(0));
        let serializer = Serializer::new();

        hashslots.insert(key, HashData::Text(value));

        Ok(serializer.serialize_simple_string("OK"))
    }

    pub fn strlen(
        hashslots: &HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        };
        let serializer = Serializer::new();
        let key = args.remove(0);
        match search_in_slot_non_mutable(hashslots, &key) {
            Ok(string_val) => Ok(serializer.serialize_integer_from_usize(&string_val.len())),
            Err(e) => match e {
                CommandError::InvalidType => Err(CommandError::InvalidType),
                _ => Ok(serializer.serialize_integer_from_usize(&0)),
            },
        }
    }

    pub fn mget(
        hashslots: &HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        let mut vec_strings: Vec<&String> = Vec::new();
        let nil =
            String::from_utf8_lossy(&serializer.serialize_null_bulk_string_value()).to_string();
        for key in args {
            match search_in_slot_non_mutable(hashslots, &key) {
                Ok(string_val) => vec_strings.push(string_val),
                Err(_) => vec_strings.push(&nil),
            }
        }
        Ok(serializer.serialize_bulk_strings_array_with_references(&vec_strings))
    }

    pub fn mset(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() % 2 != 0 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        while !args.is_empty() {
            let (key, value) = (args.remove(0), args.remove(0));
            hashslots.insert(key, HashData::Text(value));
        }
        Ok(serializer.serialize_simple_string("OK"))
    }

    pub fn decr(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = args.remove(0);
        let serializer = Serializer::new();

        let mut value_as_i64 = match search_in_slot(hashslots, &key) {
            Ok(val) => match val.parse::<i64>() {
                Ok(int) => int,
                Err(_) => return Err(CommandError::InvalidArrayStringValue),
            },
            Err(e) => match e {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => 0,
            },
        };

        value_as_i64 -= 1;
        let return_as_int = serializer.serialize_integer_from_i64(&value_as_i64);

        hashslots.insert(key, HashData::Text(value_as_i64.to_string()));

        Ok(return_as_int)
    }

    pub fn incr(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = args.remove(0);
        let serializer = Serializer::new();

        let mut value_as_i64 = match search_in_slot(hashslots, &key) {
            Ok(val) => match val.parse::<i64>() {
                Ok(int) => int,
                Err(_) => return Err(CommandError::InvalidArrayStringValue),
            },
            Err(e) => match e {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => 0,
            },
        };

        value_as_i64 += 1;
        let return_as_int = serializer.serialize_integer_from_i64(&value_as_i64);

        hashslots.insert(key, HashData::Text(value_as_i64.to_string()));

        Ok(return_as_int)
    }
}

#[cfg(test)]
mod test {
    use crate::commands::{errors::CommandError, set_commands::set::sadd};
    use hashdata::HashData;
    use std::{collections::HashMap, vec};

    use super::string::*;

    #[test]
    fn test01_appends_create_new_hashdata() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args = vec!["mykey".to_string(), "Hello".to_string()];

        let result = append(&mut hashslots, args)?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(":5\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("Hello".to_string()));
        Ok(())
    }

    #[test]
    fn test02_appends_to_an_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut hashslots, args_1);
        let args_2 = vec!["mykey".to_string(), " World".to_string()];
        let result = append(&mut hashslots, args_2)?;

        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(":11\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("Hello World".to_string()));

        Ok(())
    }

    #[test]
    fn test03_get_to_an_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut hashslots, args_1);
        let result = get(&mut hashslots, vec!["mykey".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$5\r\nHello\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test04_get_to_a_non_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let result = get(&mut hashslots, vec!["mykey".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$-1\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test05_get_to_an_invalid_type() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(&mut hashslots, vec!["mykey".to_string(), "a".to_string()]);

        let result = get(&mut hashslots, vec!["mykey".to_string()]);
        assert_eq!(Err(CommandError::InvalidType), result);

        Ok(())
    }

    #[test]
    fn test06_getdel_deletes_value_and_returns_its_value() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut hashslots, args_1);
        let result = getdel(&mut hashslots, vec!["mykey".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);
        let result = hashslots.get("mikey");

        assert_eq!("$5\r\nHello\r\n", result_as_string);
        assert_eq!(None, result);

        Ok(())
    }

    #[test]
    fn test07_getdel_to_a_non_existing_key_returns_null() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let result = getdel(&mut hashslots, vec!["mykey".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$-1\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test08_getdel_to_an_invalid_type_returns_null() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(&mut hashslots, vec!["mykey".to_string(), "a".to_string()]);

        let result = getdel(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("$-1\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test09_getrange_with_positive_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello World".to_string()];
        let _ = append(&mut hashslots, args_1);

        let result = getrange(
            &mut hashslots,
            vec!["mykey".to_string(), "0".to_string(), "4".to_string()],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$5\r\nHello\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test10_getrange_with_negative_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello World".to_string()];
        let _ = append(&mut hashslots, args_1);

        let result = getrange(
            &mut hashslots,
            vec!["mykey".to_string(), "-5".to_string(), "-1".to_string()],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$5\r\nWorld\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test11_getrange_with_invalid_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello World".to_string()];
        let _ = append(&mut hashslots, args_1);

        let result = getrange(
            &mut hashslots,
            vec!["mykey".to_string(), "-1".to_string(), "-5".to_string()],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$0\r\n\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test12_getset_to_an_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut hashslots, args_1);
        let result = getset(
            &mut hashslots,
            vec!["mykey".to_string(), "World".to_string()],
        )?;

        let result_as_string = String::from_utf8_lossy(&result);
        let element = hashslots.get("mykey").unwrap();

        assert_eq!("$5\r\nHello\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("World".to_string()));
        Ok(())
    }

    #[test]
    fn test13_getset_to_a_non_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let result = getset(&mut hashslots, vec!["mykey".to_string(), "Hi".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$-1\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test14_get_to_an_invalid_type() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(&mut hashslots, vec!["mykey".to_string(), "a".to_string()]);

        let result = getset(&mut hashslots, vec!["mykey".to_string(), "hi".to_string()]);
        assert_eq!(Err(CommandError::InvalidType), result);

        Ok(())
    }

    #[test]
    fn test15_set_to_an_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut hashslots, args_1);
        let result = set(
            &mut hashslots,
            vec!["mykey".to_string(), "World".to_string()],
        )?;

        let result_as_string = String::from_utf8_lossy(&result);
        let element = hashslots.get("mykey").unwrap();

        assert_eq!("+OK\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("World".to_string()));
        Ok(())
    }

    #[test]
    fn test16_set_to_a_non_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let result = set(
            &mut hashslots,
            vec!["mykey".to_string(), "World".to_string()],
        )?;

        let result_as_string = String::from_utf8_lossy(&result);
        let element = hashslots.get("mykey").unwrap();

        assert_eq!("+OK\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("World".to_string()));

        Ok(())
    }

    #[test]
    fn test17_set_to_an_invalid_type() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(&mut hashslots, vec!["mykey".to_string(), "a".to_string()]);

        let result = set(
            &mut hashslots,
            vec!["mykey".to_string(), "World".to_string()],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        let element = hashslots.get("mykey").unwrap();

        assert_eq!("+OK\r\n", result_as_string);
        assert_eq!(element, &HashData::Text("World".to_string()));

        Ok(())
    }

    #[test]
    fn test18_strlen_to_an_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args_1 = vec!["mykey".to_string(), "Hello".to_string()];
        let _ = append(&mut hashslots, args_1);
        let result = strlen(&hashslots, vec!["mykey".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!(":5\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test19_strlen_to_a_non_existing_key() -> Result<(), CommandError> {
        let hashslots = HashMap::new();
        let result = strlen(&hashslots, vec!["mykey".to_string()])?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!(":0\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test20_strlen_to_an_invalid_type() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(&mut hashslots, vec!["mykey".to_string(), "a".to_string()]);

        let result = strlen(&hashslots, vec!["mykey".to_string()]);
        assert_eq!(Err(CommandError::InvalidType), result);

        Ok(())
    }

    #[test]
    fn test21_mget_with_valid_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey1".to_string(), "a".to_string()]);
        let _ = append(&mut hashslots, vec!["mykey2".to_string(), "b".to_string()]);
        let _ = append(&mut hashslots, vec!["mykey3".to_string(), "c".to_string()]);

        let result = mget(
            &hashslots,
            vec![
                "mykey1".to_string(),
                "mykey2".to_string(),
                "mykey3".to_string(),
            ],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("*3\r\n$1\r\na\r\n$1\r\nb\r\n$1\r\nc\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test21_mget_with_an_invalid_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey1".to_string(), "a".to_string()]);
        let _ = append(&mut hashslots, vec!["mykey3".to_string(), "c".to_string()]);

        let result = mget(
            &hashslots,
            vec![
                "mykey1".to_string(),
                "mykey2".to_string(),
                "mykey3".to_string(),
            ],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("*3\r\n$1\r\na\r\n$-1\r\n$1\r\nc\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test22_mget_with_two_invalid_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey1".to_string(), "a".to_string()]);
        let _ = sadd(&mut hashslots, vec!["mykey3".to_string(), "c".to_string()]);

        let result = mget(
            &hashslots,
            vec![
                "mykey1".to_string(),
                "mykey2".to_string(),
                "mykey3".to_string(),
            ],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("*3\r\n$1\r\na\r\n$-1\r\n$-1\r\n", result_as_string);

        Ok(())
    }

    #[test]
    fn test23_mset_with_valid_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey1".to_string(), "a".to_string()]);
        let _ = append(&mut hashslots, vec!["mykey2".to_string(), "b".to_string()]);

        let result = mset(
            &mut hashslots,
            vec![
                "mykey1".to_string(),
                "c".to_string(),
                "mykey2".to_string(),
                "d".to_string(),
            ],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("+OK\r\n", result_as_string);

        let element_1 = hashslots.get("mykey1").unwrap();
        assert_eq!(element_1, &HashData::Text("c".to_string()));
        let element_2 = hashslots.get("mykey2").unwrap();
        assert_eq!(element_2, &HashData::Text("d".to_string()));
        assert_eq!("+OK\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test24_mget_with_a_non_existent_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey1".to_string(), "a".to_string()]);

        let result = mset(
            &mut hashslots,
            vec![
                "mykey1".to_string(),
                "c".to_string(),
                "mykey2".to_string(),
                "d".to_string(),
            ],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("+OK\r\n", result_as_string);

        let element_1 = hashslots.get("mykey1").unwrap();
        assert_eq!(element_1, &HashData::Text("c".to_string()));
        let element_2 = hashslots.get("mykey2").unwrap();
        assert_eq!(element_2, &HashData::Text("d".to_string()));
        assert_eq!("+OK\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test25_mget_with_a_invalid_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey1".to_string(), "a".to_string()]);
        let _ = sadd(&mut hashslots, vec!["mykey2".to_string(), "b".to_string()]);

        let result = mset(
            &mut hashslots,
            vec![
                "mykey1".to_string(),
                "c".to_string(),
                "mykey2".to_string(),
                "d".to_string(),
            ],
        )?;
        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!("+OK\r\n", result_as_string);

        let element_1 = hashslots.get("mykey1").unwrap();
        assert_eq!(element_1, &HashData::Text("c".to_string()));
        let element_2 = hashslots.get("mykey2").unwrap();
        assert_eq!(element_2, &HashData::Text("d".to_string()));
        assert_eq!("+OK\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test26_decr_with_a_valid_value() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey".to_string(), "16".to_string()]);

        let result = decr(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(element, &HashData::Text("15".to_string()));
        assert_eq!(":15\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test27_decr_with_a_valid_value_negative() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(
            &mut hashslots,
            vec!["mykey".to_string(), "-100".to_string()],
        );

        let result = decr(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(element, &HashData::Text("-101".to_string()));
        assert_eq!(":-101\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test28_decr_with_a_non_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();

        let result = decr(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(element, &HashData::Text("-1".to_string()));
        assert_eq!(":-1\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test29_decr_with_an_invalid_type() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(
            &mut hashslots,
            vec!["mykey".to_string(), "-100".to_string()],
        );

        let result = decr(&mut hashslots, vec!["mykey".to_string()]);

        assert_eq!(Err(CommandError::InvalidType), result);
        Ok(())
    }

    #[test]
    fn test30_incr_with_a_valid_value() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(&mut hashslots, vec!["mykey".to_string(), "16".to_string()]);

        let result = incr(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(element, &HashData::Text("17".to_string()));
        assert_eq!(":17\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test31_incr_with_a_valid_value_negative() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = append(
            &mut hashslots,
            vec!["mykey".to_string(), "-100".to_string()],
        );

        let result = incr(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(element, &HashData::Text("-99".to_string()));
        assert_eq!(":-99\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test32_incr_with_a_non_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();

        let result = incr(&mut hashslots, vec!["mykey".to_string()])?;
        let result_as_string = String::from_utf8_lossy(&result);

        let element = hashslots.get("mykey").unwrap();
        assert_eq!(element, &HashData::Text("1".to_string()));
        assert_eq!(":1\r\n", result_as_string);
        Ok(())
    }

    #[test]
    fn test33_incr_with_an_invalid_type() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let _ = sadd(
            &mut hashslots,
            vec!["mykey".to_string(), "-100".to_string()],
        );

        let result = incr(&mut hashslots, vec!["mykey".to_string()]);

        assert_eq!(Err(CommandError::InvalidType), result);
        Ok(())
    }
}
