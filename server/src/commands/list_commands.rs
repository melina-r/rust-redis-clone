//Implemented commands: LPUSH RPUSH LPOP RPOP LSET LINDEX LINSERT LTRIM LLEN LMOVE LREM LRANGE

pub mod list {

    use protocol::serializer::Serializer;
    use std::collections::{HashMap, VecDeque};

    use crate::commands::errors::CommandError;
    use hashdata::HashData;

    //It searchs in the hashslots for a key value, and if key exists and it's value has type HashData::List it returns the value inside
    //HashData::List wrapped in a Result.
    pub fn search_in_slot<'a>(
        hashslots: &'a mut HashMap<String, HashData>,
        key: &String,
    ) -> Result<&'a mut VecDeque<String>, CommandError> {
        match hashslots.get_mut(key) {
            Some(value) => match value {
                HashData::List(list_val) => Ok(list_val),
                HashData::Set(_) => Err(CommandError::InvalidType),
                HashData::Text(_) => Err(CommandError::InvalidType),
            },
            None => Err(CommandError::NoValueAssociated),
        }
    }

    //Insert all the specified values at the head of the list stored at key.
    //If key does not exist, it is created as empty list before performing the push operations.
    //When key holds a value that is not a list, an error is returned. Returns the length of the list after the push operation.
    pub fn lpush(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() < 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let mut new_list: VecDeque<String> = VecDeque::new();
        let mut list = &mut new_list;
        let key = elements.remove(0);
        let mut exists = true;
        match search_in_slot(hashslots, &key) {
            Ok(val_list) => list = val_list,
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => exists = false,
                _ => return Err(CommandError::InvalidType),
            },
        }
        for element in elements {
            list.push_front(element);
        }
        let list_len = list.len();
        if !exists {
            hashslots.insert(key, HashData::List(new_list));
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_integer_from_usize(&list_len))
    }

    //Insert all the specified values at the tail of the list stored at key.
    //If key does not exist, it is created as empty list before performing the push operations.
    //When key holds a value that is not a list, an error is returned. Returns the length of the list after the push operation.
    pub fn rpush(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() < 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let mut new_list: VecDeque<String> = VecDeque::new();
        let mut list = &mut new_list;
        let key = elements.remove(0);
        let mut exists = true;
        match search_in_slot(hashslots, &key) {
            Ok(val_list) => list = val_list,
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => exists = false,
                _ => return Err(CommandError::InvalidType),
            },
        }
        for element in elements {
            list.push_back(element);
        }
        let list_len = list.len();
        if !exists {
            hashslots.insert(key, HashData::List(new_list));
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_integer_from_usize(&list_len))
    }

    //Returns the length of the list stored at key. If key does not exist, it is interpreted as an
    // empty list and 0 is returned. An error is returned when the value stored at key is not a list.
    pub fn llen(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let serializer = Serializer::new();
        match search_in_slot(hashslots, &key) {
            Ok(val_list) => Ok(serializer.serialize_integer_from_usize(&val_list.len())),
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => Ok(serializer.serialize_integer_from_usize(&0)),
                _ => Err(CommandError::InvalidType),
            },
        }
    }

    //Sets the list element at index to element.
    //An error is returned for out of range indexes.
    //Returns "OK" if everything goes okay.
    pub fn lset(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 3 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let mut index = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };
        let value = elements.remove(0);

        match search_in_slot(hashslots, &key) {
            Ok(val_list) => {
                match index < 0 {
                    true => {
                        let mut position = val_list.len();
                        while index != 0 {
                            if position == 0 {
                                return Err(CommandError::ListOutOfBounds);
                            }
                            position -= 1;
                            index += 1;
                        }
                        val_list[position] = value;
                    }
                    false => {
                        let position: usize = match index.try_into() {
                            Ok(val) => val,
                            Err(_) => return Err(CommandError::ListOutOfBounds),
                        };
                        match position >= val_list.len() {
                            true => return Err(CommandError::ListOutOfBounds),
                            false => val_list[position] = value,
                        }
                    }
                };
            }
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => return Err(CommandError::NoValueAssociated),
                _ => return Err(CommandError::InvalidType),
            },
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_simple_string("OK"))
    }

    //Removes and returns the first elements of the list stored at key.
    //By default, the command pops a single element from the beginning of the list. When provided with the optional count argument,
    //the reply will consist of up to count elements, depending on the list's length.
    pub fn lpop(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let serializer = Serializer::new();
        let list = match search_in_slot(hashslots, &key) {
            Ok(val_list) => val_list,
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => {
                    return Ok(serializer.serialize_null_bulk_string_value());
                }
                _ => return Err(CommandError::InvalidType),
            },
        };

        if elements.is_empty() {
            if let Some(val) = list.pop_front() {
                return Ok(serializer.serialize_bulk_string(&val));
            } else {
                return Ok(serializer.serialize_null_bulk_string_value());
            }
        };

        let size = match elements.remove(0).parse::<usize>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };

        let mut values: Vec<String> = Vec::new();
        for _n in 0..size {
            if let Some(val) = list.pop_front() {
                values.push(val);
            }
        }

        Ok(serializer.serialize_bulk_strings_array(&values))
    }

    //Removes and returns the first elements of the list stored at key.
    //By default, the command pops a single element from the beginning of the list. When provided with the optional count argument,
    //the reply will consist of up to count elements, depending on the list's length.
    pub fn rpop(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let serializer = Serializer::new();
        let list = match search_in_slot(hashslots, &key) {
            Ok(val_list) => val_list,
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => {
                    return Ok(serializer.serialize_null_bulk_string_value());
                }
                _ => return Err(CommandError::InvalidType),
            },
        };

        if elements.is_empty() {
            if let Some(val) = list.pop_back() {
                return Ok(serializer.serialize_bulk_string(&val));
            } else {
                return Ok(serializer.serialize_null_bulk_string_value());
            }
        };

        let size = match elements.remove(0).parse::<usize>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidArrayStringValue),
        };

        let mut values: Vec<String> = Vec::new();
        for _n in 0..size {
            if let Some(val) = list.pop_back() {
                values.push(val);
            }
        }

        Ok(serializer.serialize_bulk_strings_array(&values))
    }

    //Atomically returns and removes the first/last element (head/tail depending on the wherefrom argument) of the list stored at source,
    //and pushes the element at the first/last element (head/tail depending on the whereto argument) of the list stored at destination.
    //Return a bulk string with the poped element or nil if the list is empty.
    pub fn lmove(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 4 {
            return Err(CommandError::InvalidArrayStringSize);
        }

        let source_list = elements.remove(0);
        let destination_list = elements.remove(0);
        let position_source = elements.remove(0);
        let position_destination = elements.remove(0);

        let vec_string: Vec<String> = vec![source_list];

        let result = match position_source.as_str() {
            "RIGHT" => rpop(hashslots, vec_string),
            "LEFT" => lpop(hashslots, vec_string),
            &_ => return Err(CommandError::InvalidArrayStringValue),
        };

        let poped_value = result?;
        let serializer = Serializer::new();
        let value_string = match parse_bulk_string_to_string(&poped_value) {
            Ok(val) => val,
            Err(_) => return Ok(serializer.serialize_null_bulk_string_value()),
        };

        let mut vec_string: Vec<String> = vec![destination_list];
        vec_string.push(value_string);

        let _ = match position_destination.as_str() {
            "RIGHT" => rpush(hashslots, vec_string),
            "LEFT" => lpush(hashslots, vec_string),
            &_ => return Err(CommandError::InvalidArrayStringValue),
        };

        Ok(poped_value)
    }

    pub fn linsert(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 4 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let serializer = Serializer::new();
        let key_source_list = elements.remove(0);
        let position_to_insert = elements.remove(0);
        let pivot = elements.remove(0);
        let value_to_insert = elements.remove(0);

        let list_len: usize;
        match search_in_slot(hashslots, &key_source_list) {
            Ok(val_list) => {
                match val_list.iter().position(|x| *x == pivot) {
                    Some(pos) => match position_to_insert.as_str() {
                        "AFTER" => val_list.insert(pos + 1, value_to_insert),
                        "BEFORE" => val_list.insert(pos, value_to_insert),
                        &_ => return Err(CommandError::InvalidArrayStringValue),
                    },
                    None => return Ok(serializer.serialize_integer_from_i16(&-1)),
                };
                list_len = val_list.len();
            }
            Err(comm_err) => match comm_err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                CommandError::NoValueAssociated => {
                    return Ok(serializer.serialize_integer_from_usize(&0));
                }
                _ => return Err(CommandError::InvalidType),
            },
        }
        Ok(serializer.serialize_integer_from_usize(&list_len))
    }

    //Returns the element at index index in the list stored at key. The index is zero-based, so 0 means the first element,
    //1 the second element and so on. Negative indices can be used to designate elements starting at the tail of the list.
    //Here, -1 means the last element, -2 means the penultimate and so forth.

    //When the value at key is not a list, an error is returned.

    pub fn lindex(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let index = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };
        let serializer = Serializer::new();
        match search_in_slot(hashslots, &key) {
            Ok(val_list) => {
                let mut position: i32 = val_list.len().try_into().unwrap_or(0);
                match index < 0 {
                    true => position += index,
                    false => position = index,
                };
                match <i32 as TryInto<usize>>::try_into(position) {
                    Ok(val) => match val >= val_list.len() {
                        true => Ok(serializer.serialize_null_bulk_string_value()),
                        false => Ok(serializer.serialize_bulk_string(&val_list[val])),
                    },
                    Err(_) => Ok(serializer.serialize_null_bulk_string_value()),
                }
            }
            Err(comm_err) => match comm_err {
                CommandError::NoValueAssociated => Err(CommandError::NoValueAssociated),
                _ => Err(CommandError::InvalidType),
            },
        }
    }

    //Trim an existing list so that it will contain only the specified range of elements specified.
    //Both start and stop are zero-based indexes, where 0 is the first element of the list (the head), 1 the next element and so on.
    //For example: LTRIM foobar 0 2 will modify the list stored at foobar so that only the first three elements of the list will remain.
    pub fn ltrim(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 3 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let mut start_trim = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };

        let mut end_trim = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };

        let list_len: i32 = match search_in_slot(hashslots, &key)?.len().try_into() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };

        if start_trim < 0 {
            start_trim += list_len;
            if start_trim < 0 {
                start_trim = 0;
            }
        };

        match end_trim < 0 {
            true => end_trim += list_len,
            false => {
                if end_trim >= list_len {
                    end_trim = list_len - 1;
                }
            }
        };

        if (start_trim > end_trim)
            || (start_trim < 0 && end_trim < 0)
            || (start_trim > (list_len - 1))
        {
            hashslots.remove(&key);
        } else {
            let list = search_in_slot(hashslots, &key)?;
            while end_trim != (list_len - 1) {
                list.pop_back();
                end_trim += 1;
            }
            while start_trim != 0 {
                list.pop_front();
                start_trim -= 1;
            }
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_simple_string("OK"))
    }

    //Removes the first count occurrences of elements equal to element from the list stored at key. The count argument influences the operation in the following ways:

    //count > 0: Remove elements equal to element moving from head to tail.
    //count < 0: Remove elements equal to element moving from tail to head.
    //count = 0: Remove all elements equal to element.

    //Note that non-existing keys are treated like empty lists, so when key does not exist, the command will always return 0.
    pub fn lrem(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 3 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let count = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };
        let value = elements.remove(0);
        let serializer = Serializer::new();
        let list = match search_in_slot(hashslots, &key) {
            Ok(val_list) => val_list,
            Err(_) => return Ok(serializer.serialize_integer_from_usize(&0)),
        };

        let mut times_remove: usize = match count.abs().try_into() {
            Ok(val) => val,
            Err(_) => return Ok(serializer.serialize_integer_from_usize(&0)),
        };

        let mut position = 0;
        if count == 0 {
            while position < list.len() {
                if list[position] == value {
                    list.remove(position);
                } else {
                    position += 1;
                }
            }
        } else {
            match count > 0 {
                true => {
                    while times_remove != 0 && position < list.len() {
                        if list[position] == value {
                            list.remove(position);
                            times_remove -= 1;
                        } else {
                            position += 1;
                        }
                    }
                }
                false => {
                    position = list.len() - 1;
                    while times_remove != 0 && position != 0 {
                        if list[position] == value {
                            list.remove(position);
                            times_remove -= 1;
                            position -= 1
                        } else {
                            position -= 1;
                        }
                    }
                }
            }
        }

        Ok(serializer.serialize_integer_from_usize(&list.len()))
    }

    //Returns the specified elements of the list stored at key. The offsets start and stop are zero-based indexes,
    //with 0 being the first element of the list (the head of the list), 1 being the next element and so on.

    //These offsets can also be negative numbers indicating offsets starting at the end of the list.
    //For example, -1 is the last element of the list, -2 the penultimate, and so on.

    pub fn lrange(
        hashslots: &mut HashMap<String, HashData>,
        mut elements: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if elements.len() != 3 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = elements.remove(0);
        let mut start_trim = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };

        let mut end_trim = match elements.remove(0).parse::<i32>() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };

        let list_len: i32 = match search_in_slot(hashslots, &key)?.len().try_into() {
            Ok(val) => val,
            Err(_) => return Err(CommandError::InvalidType),
        };

        if start_trim < 0 {
            start_trim += list_len;
            if start_trim < 0 {
                start_trim = 0;
            }
        };

        match end_trim < 0 {
            true => end_trim += list_len,
            false => {
                if end_trim >= list_len {
                    end_trim = list_len - 1;
                }
            }
        };
        let serializer = Serializer::new();
        if (start_trim > end_trim)
            || (start_trim < 0 && end_trim < 0)
            || (start_trim > (list_len - 1))
        {
            Ok(serializer.serialize_bulk_strings_array(&[]))
        } else {
            let mut values: Vec<&String> = Vec::new();
            let list = search_in_slot(hashslots, &key)?;

            while start_trim <= end_trim {
                values.push(&list[start_trim.try_into().unwrap_or(0)]);
                start_trim += 1;
            }
            Ok(serializer.serialize_bulk_strings_array_with_references(&values))
        }
    }

    fn parse_bulk_string_to_string(bulk_string: &[u8]) -> Result<String, String> {
        let nil_value = String::from("$-1\r\n");
        let mut string = String::from_utf8_lossy(bulk_string).to_string();

        if string == nil_value {
            Err(nil_value)
        } else {
            let mut offset = string.find('\n').unwrap_or(string.len());
            string.replace_range(..(offset + 1), "");
            offset = string.find('\n').unwrap_or(string.len());
            string.replace_range((offset - 1).., "");
            Ok(string)
        }
    }
}
/*
#[cfg(test)]
mod test {
    use crate::{
        commands::errors::CommandError, commands::list_commands::list::*,
    };
    use hashdata::HashData;
    use std::{collections::{HashMap, VecDeque}, vec};

    fn compare_lists(hashslots: &mut HashMap<String, HashData>, key: String, elements: Vec<String>) {
        let mut list = VecDeque::new();
        let mut list_referencing = &mut list;
        if let Some(HashData::List(val)) = hashslots.get_mut(&key) {
            list_referencing = val;
        }

        let mut result: VecDeque<String> = VecDeque::new();
        for value in elements {
            result.push_back(value);
        }

        assert_eq!(result, *list_referencing);
    }
    #[test]
    fn test01_rpush_creates_new_list_and_push() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];

        assert_eq!(None, hashslots.get(&"Herramientas".to_string()));

        let _ = rpush(&mut hashslots, elements);

        let compare_list = vec![
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
    }

    #[test]
    fn test02_rpush_used_twice_times() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];

        assert_eq!(None, hashslots.get(&"Herramientas".to_string()));

        let _ = rpush(&mut hashslots, elements);

        let more_elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pinza".to_string(),
            "llave_inglesa".to_string(),
        ];
        let _ = rpush(&mut hashslots, more_elements);

        let compare_list = vec![
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "pinza".to_string(),
            "llave_inglesa".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
    }

    #[test]
    fn test03_lpush_creates_new_list_and_push() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];

        assert_eq!(None, hashslots.get(&"Herramientas".to_string()));

        let _ = lpush(&mut hashslots, elements);

        let compare_list = vec![
            "destornillador".to_string(),
            "martillo".to_string(),
            "pala".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
    }

    #[test]
    fn test04_lpush_used_twice_times() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];

        assert_eq!(None, hashslots.get(&"Herramientas".to_string()));

        let _ = lpush(&mut hashslots, elements);

        let more_elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pinza".to_string(),
            "llave_inglesa".to_string(),
        ];
        let _ = lpush(&mut hashslots, more_elements);

        let compare_list = vec![
            "llave_inglesa".to_string(),
            "pinza".to_string(),
            "destornillador".to_string(),
            "martillo".to_string(),
            "pala".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
    }

    #[test]
    fn test05_llen_non_existing_key_returns_0() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let key_searched = vec!["Herramientas".to_string()];

        let result = llen(&mut hashslots, key_searched)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":0\r\n".to_string(), result);

        Ok(())
    }

    #[test]
    fn test06_llen_returns_list_size() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let key_and_elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = lpush(&mut hashslots, key_and_elements);

        let key_searched = vec!["Herramientas".to_string()];
        let result = llen(&mut hashslots, key_searched)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":3\r\n".to_string(), result);

        Ok(())
    }

    #[test]
    fn test07_lset_with_positive_index() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let set_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "2".to_string(),
            "llave_allen".to_string(),
        ];
        let _ = lset(&mut hashslots, set_message);

        let compare_list = vec![
            "pala".to_string(),
            "martillo".to_string(),
            "llave_allen".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
    }

    #[test]
    fn test08_lset_with_negative_index() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let set_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "-2".to_string(),
            "llave_allen".to_string(),
        ];
        let _ = lset(&mut hashslots, set_message);

        let compare_list = vec![
            "pala".to_string(),
            "llave_allen".to_string(),
            "destornillador".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
    }

    #[test]
    fn test09_lset_with_positive_index_throw_out_of_bounds() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let set_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "3".to_string(),
            "llave_allen".to_string(),
        ];
        let result = lset(&mut hashslots, set_message);

        assert_eq!(result, Err(CommandError::ListOutOfBounds));
    }

    #[test]
    fn test10_lset_with_negative_index_throw_out_of_bounds() {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let set_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "-4".to_string(),
            "llave_allen".to_string(),
        ];
        let result = lset(&mut hashslots, set_message);

        assert_eq!(result, Err(CommandError::ListOutOfBounds));
    }

    #[test]
    fn test11_lpop_without_count_returns_bulk_string() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let pop_message: Vec<String> = vec!["Herramientas".to_string()];

        let result = lpop(&mut hashslots, pop_message)?;
        let result = String::from_utf8_lossy(&result);
        assert_eq!(result, "$4\r\npala\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test12_lpop_count_2_elements_returns_bulk_string() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = lpop(&mut hashslots, pop_message)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(result, "*2\r\n$4\r\npala\r\n$8\r\nmartillo\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test13_lpop_returns_nil_bulk_if_key_invalid() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();

        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = lpop(&mut hashslots, pop_message)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(result, "$-1\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test14_rpop_without_count_returns_bulk_string() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let pop_message: Vec<String> = vec!["Herramientas".to_string()];

        let result = rpop(&mut hashslots, pop_message)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(result, "$14\r\ndestornillador\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test15_rpop_count_2_elements_returns_bulk_string() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, elements);

        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = rpop(&mut hashslots, pop_message)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(
            result,
            "*2\r\n$14\r\ndestornillador\r\n$8\r\nmartillo\r\n".to_string()
        );

        Ok(())
    }

    #[test]
    fn test16_rpop_returns_nil_bulk_if_key_invalid() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();

        let pop_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];

        let result = lpop(&mut hashslots, pop_message)?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(result, "$-1\r\n".to_string());
        Ok(())
    }

    #[test]
    fn test17_lmove_pops_correctly_right() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let dest_list: Vec<String> =
            vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = rpush(&mut hashslots, source_list);
        let _ = rpush(&mut hashslots, dest_list);

        let move_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "Items".to_string(),
            "RIGHT".to_string(),
            "LEFT".to_string(),
        ];
        let result_move = lmove(&mut hashslots, move_message)?;
        let result_move = String::from_utf8_lossy(&result_move);

        let compare_list = vec!["pala".to_string(), "martillo".to_string()];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!("$14\r\ndestornillador\r\n".to_string(), result_move);
        Ok(())
    }

    #[test]
    fn test18_lmove_pops_correctly_left() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let dest_list: Vec<String> =
            vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = rpush(&mut hashslots, source_list);
        let _ = rpush(&mut hashslots, dest_list);

        let move_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "Items".to_string(),
            "LEFT".to_string(),
            "LEFT".to_string(),
        ];
        let result_move = lmove(&mut hashslots, move_message)?;
        let result_move = String::from_utf8_lossy(&result_move);

        let compare_list = vec!["martillo".to_string(), "destornillador".to_string()];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!("$4\r\npala\r\n".to_string(), result_move);

        Ok(())
    }

    #[test]
    fn test19_lmove_pushes_correctly_right() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let dest_list: Vec<String> =
            vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = rpush(&mut hashslots, source_list);
        let _ = rpush(&mut hashslots, dest_list);

        let move_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "Items".to_string(),
            "LEFT".to_string(),
            "RIGHT".to_string(),
        ];
        let result_move = lmove(&mut hashslots, move_message)?;
        let result_move = String::from_utf8_lossy(&result_move);

        let compare_list = vec!["espada".to_string(), "hoz".to_string(), "pala".to_string()];
        self::compare_lists(&mut hashslots, "Items".to_string(), compare_list);
        assert_eq!("$4\r\npala\r\n".to_string(), result_move);

        Ok(())
    }

    #[test]
    fn test20_lmove_pushes_correctly_left() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let dest_list: Vec<String> =
            vec!["Items".to_string(), "espada".to_string(), "hoz".to_string()];
        let _ = rpush(&mut hashslots, source_list);
        let _ = rpush(&mut hashslots, dest_list);

        let move_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "Items".to_string(),
            "RIGHT".to_string(),
            "LEFT".to_string(),
        ];
        let result_move = lmove(&mut hashslots, move_message)?;
        let result_move = String::from_utf8_lossy(&result_move);

        let compare_list = vec![
            "destornillador".to_string(),
            "espada".to_string(),
            "hoz".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Items".to_string(), compare_list);
        assert_eq!("$14\r\ndestornillador\r\n".to_string(), result_move);

        Ok(())
    }
    #[test]
    fn test21_lmove_used_in_the_same_list() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let move_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "Herramientas".to_string(),
            "RIGHT".to_string(),
            "LEFT".to_string(),
        ];
        let result_move = lmove(&mut hashslots, move_message)?;
        let result_move = String::from_utf8_lossy(&result_move);

        let compare_list = vec![
            "destornillador".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!("$14\r\ndestornillador\r\n".to_string(), result_move);

        Ok(())
    }

    #[test]
    fn test22_lmove_returns_nil_on_non_existing_source() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();

        let move_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "Items".to_string(),
            "RIGHT".to_string(),
            "LEFT".to_string(),
        ];
        let result_move = lmove(&mut hashslots, move_message)?;
        let result_move = String::from_utf8_lossy(&result_move);

        assert_eq!("$-1\r\n".to_string(), result_move);
        Ok(())
    }

    #[test]
    fn test23_linsert_after_a_pivot() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let insert_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "AFTER".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
        ];
        let insert_result = linsert(&mut hashslots, insert_message)?;
        let insert_result = String::from_utf8_lossy(&insert_result);

        let compare_list = vec![
            "pala".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
            "destornillador".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!(":4\r\n".to_string(), insert_result);

        Ok(())
    }

    #[test]
    fn test24_linsert_before_a_pivot() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let insert_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "BEFORE".to_string(),
            "pala".to_string(),
            "pinza".to_string(),
        ];
        let insert_result = linsert(&mut hashslots, insert_message)?;
        let insert_result = String::from_utf8_lossy(&insert_result);

        let compare_list = vec![
            "pinza".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!(":4\r\n".to_string(), insert_result);
        Ok(())
    }

    #[test]
    fn test25_lindex_with_positive_index() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let index_message: Vec<String> = vec!["Herramientas".to_string(), "2".to_string()];
        let index_result = lindex(&mut hashslots, index_message)?;
        let index_result = String::from_utf8_lossy(&index_result);

        assert_eq!("$8\r\nmartillo\r\n".to_string(), index_result);
        Ok(())
    }

    #[test]
    fn test26_lindex_with_negative_index() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let index_message: Vec<String> = vec!["Herramientas".to_string(), "-4".to_string()];
        let index_result = lindex(&mut hashslots, index_message)?;
        let index_result = String::from_utf8_lossy(&index_result);

        assert_eq!("$11\r\nllave_allen\r\n".to_string(), index_result);
        Ok(())
    }

    #[test]
    fn test27_lindex_with_positive_out_of_bounds_index() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let index_message: Vec<String> = vec!["Herramientas".to_string(), "4".to_string()];
        let index_result = lindex(&mut hashslots, index_message)?;
        let index_result = String::from_utf8_lossy(&index_result);

        assert_eq!("$-1\r\n".to_string(), index_result);
        Ok(())
    }

    #[test]
    fn test28_lindex_with_negative_out_of_bounds_index() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let index_message: Vec<String> = vec!["Herramientas".to_string(), "-5".to_string()];
        let index_result = lindex(&mut hashslots, index_message)?;
        let index_result = String::from_utf8_lossy(&index_result);

        assert_eq!("$-1\r\n".to_string(), index_result);
        Ok(())
    }

    #[test]
    fn test29_ltrim_with_positive_start_and_end() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let trim_message: Vec<String> =
            vec!["Herramientas".to_string(), "2".to_string(), "3".to_string()];
        let trim_result = ltrim(&mut hashslots, trim_message)?;
        let trim_result = String::from_utf8_lossy(&trim_result);

        let compare_list = vec!["martillo".to_string(), "destornillador".to_string()];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!("+OK\r\n".to_string(), trim_result);
        Ok(())
    }

    #[test]
    fn test30_ltrim_with_negative_start_and_end() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let trim_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "-4".to_string(),
            "-3".to_string(),
        ];
        let trim_result = ltrim(&mut hashslots, trim_message)?;
        let trim_result = String::from_utf8_lossy(&trim_result);

        let compare_list = vec!["llave_allen".to_string(), "pala".to_string()];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!("+OK\r\n".to_string(), trim_result);
        Ok(())
    }

    #[test]
    fn test31_ltrim_removes_key_if_start_greater_than_end() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let trim_message: Vec<String> =
            vec!["Herramientas".to_string(), "1".to_string(), "0".to_string()];
        let trim_result = ltrim(&mut hashslots, trim_message)?;
        let trim_result = String::from_utf8_lossy(&trim_result);

        assert_eq!(hashslots.get(&"Herramientas".to_string()), None);
        assert_eq!("+OK\r\n".to_string(), trim_result);
        Ok(())
    }

    #[test]
    fn test32_ltrim_removes_key_if_start_greater_than_list_len() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let trim_message: Vec<String> =
            vec!["Herramientas".to_string(), "6".to_string(), "8".to_string()];
        let trim_result = ltrim(&mut hashslots, trim_message)?;
        let trim_result = String::from_utf8_lossy(&trim_result);

        assert_eq!(hashslots.get(&"Herramientas".to_string()), None);
        assert_eq!("+OK\r\n".to_string(), trim_result);
        Ok(())
    }

    #[test]
    fn test33_lrem_with_positive_count() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "pala".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let rem_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "2".to_string(),
            "pala".to_string(),
        ];
        let rem_result = lrem(&mut hashslots, rem_message)?;
        let rem_result = String::from_utf8_lossy(&rem_result);

        let compare_list = vec![
            "martillo".to_string(),
            "destornillador".to_string(),
            "pala".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!(":3\r\n".to_string(), rem_result);
        Ok(())
    }

    #[test]
    fn test34_lrem_with_negative_count() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "pala".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let rem_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "-2".to_string(),
            "pala".to_string(),
        ];
        let rem_result = lrem(&mut hashslots, rem_message)?;
        let rem_result = String::from_utf8_lossy(&rem_result);

        let compare_list = vec![
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
        ];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!(":3\r\n".to_string(), rem_result);
        Ok(())
    }

    #[test]
    fn test35_lrem_remove_all() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "pala".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "pala".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let rem_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "0".to_string(),
            "pala".to_string(),
        ];
        let rem_result = lrem(&mut hashslots, rem_message)?;
        let rem_result = String::from_utf8_lossy(&rem_result);

        let compare_list = vec!["martillo".to_string(), "destornillador".to_string()];
        self::compare_lists(&mut hashslots, "Herramientas".to_string(), compare_list);
        assert_eq!(":2\r\n".to_string(), rem_result);
        Ok(())
    }

    #[test]
    fn test36_lrange_with_positive_start_and_end() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let range_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "-4".to_string(),
            "-1".to_string(),
        ];
        let range_result = lrange(&mut hashslots, range_message)?;
        let range_result = String::from_utf8_lossy(&range_result);

        assert_eq!(
            "*4\r\n$8\r\nmartillo\r\n$14\r\ndestornillador\r\n$11\r\nllave_allen\r\n$4\r\npala\r\n"
                .to_string(),
            range_result
        );
        Ok(())
    }

    #[test]
    fn test37_lrange_with_negative_start_and_end() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let range_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "-4".to_string(),
            "-1".to_string(),
        ];
        let range_result = lrange(&mut hashslots, range_message)?;
        let range_result = String::from_utf8_lossy(&range_result);

        assert_eq!(
            "*4\r\n$8\r\nmartillo\r\n$14\r\ndestornillador\r\n$11\r\nllave_allen\r\n$4\r\npala\r\n"
                .to_string(),
            range_result
        );
        Ok(())
    }

    #[test]
    fn test38_lrange_with_complete_range() -> Result<(), CommandError> {
                let mut hashslots = HashMap::new();
        let source_list: Vec<String> = vec![
            "Herramientas".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
            "martillo".to_string(),
            "destornillador".to_string(),
            "llave_allen".to_string(),
            "pala".to_string(),
        ];
        let _ = rpush(&mut hashslots, source_list);

        let range_message: Vec<String> = vec![
            "Herramientas".to_string(),
            "0".to_string(),
            "-1".to_string(),
        ];
        let range_result = lrange(&mut hashslots, range_message)?;
        let range_result = String::from_utf8_lossy(&range_result);

        assert_eq!("*6\r\n$11\r\nllave_allen\r\n$4\r\npala\r\n$8\r\nmartillo\r\n$14\r\ndestornillador\r\n$11\r\nllave_allen\r\n$4\r\npala\r\n".to_string(), range_result);
        Ok(())
    }
}
 */
