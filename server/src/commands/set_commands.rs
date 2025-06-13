/*
Comandos Sets:
SADD            key         member          [member ...] OK
SCARD           key                                      OK
SDIFF           key         [key ...]                    OK
SINTER          key         [key ...]                    OK
SINTERCARD      numkeys     key             [key ...]       [LIMIT limit]
SISMEMBER       key         member                       OK
SMEMBERS        key                                      OK
SMOVE           source      destination     member       OK
SPOP            key         [count]                      OK
SREM            key         member          [member ...] OK
SSCAN           key         cursor          [MATCH pattern] [COUNT count]
SUNION          key         [key ...]                    OK
*/

pub mod set {
    use std::collections::{HashMap, HashSet};

    use protocol::serializer::Serializer;

    use crate::commands::errors::CommandError;
    use hashdata::HashData;

    //It searchs in the node for a key value, and if key exists and it's value has type HashData::List it returns the value inside
    //HashData::List wrapped in a Result.
    fn search_in_slot<'a>(
        hashslots: &'a mut HashMap<String, HashData>,
        key: &String,
    ) -> Result<&'a mut HashSet<String>, CommandError> {
        match hashslots.get_mut(key) {
            Some(value) => match value {
                HashData::Set(set_val) => Ok(set_val),
                HashData::List(_) => Err(CommandError::InvalidType),
                HashData::Text(_) => Err(CommandError::InvalidType),
            },
            None => Err(CommandError::NoValueAssociated),
        }
    }

    fn search_in_slot_non_mutable<'a>(
        hashslots: &'a HashMap<String, HashData>,
        key: &String,
    ) -> Result<&'a HashSet<String>, CommandError> {
        match hashslots.get(key) {
            Some(value) => match value {
                HashData::Set(set_val) => Ok(set_val),
                HashData::List(_) => Err(CommandError::InvalidType),
                HashData::Text(_) => Err(CommandError::InvalidType),
            },
            None => Err(CommandError::NoValueAssociated),
        }
    }

    //Add the specified members to the set stored at key. Specified members that are already a member of this set are ignored.
    //If key does not exist, a new set is created before adding the specified members.

    //An error is returned when the value stored at key is not a set.
    pub fn sadd(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let mut new_set = HashSet::new();
        let mut set = &mut new_set;
        let mut exists = true;
        let key = args.remove(0);
        match hashslots.get_mut(&key) {
            Some(value) => match value {
                HashData::Set(set_val) => set = set_val,
                HashData::List(_) => return Err(CommandError::InvalidType),
                HashData::Text(_) => return Err(CommandError::InvalidType),
            },
            None => exists = false,
        }

        let mut elements_len = args.len();

        while !args.is_empty() {
            if set.contains(&args[0]) {
                elements_len -= 1;
            }
            set.insert(args.remove(0));
        }

        if !exists {
            hashslots.insert(key, HashData::Set(new_set));
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_integer_from_usize(&elements_len))
    }

    //Returns the members of the set resulting from the intersection of all the given sets.
    //Keys that do not exist are considered to be empty sets.
    pub fn sinter(
        hashslots: &mut HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let mut intersection: Vec<&String> = match search_in_slot_non_mutable(hashslots, &args[0]) {
            Ok(set) => set.iter().collect(),
            Err(_) => Vec::new(),
        };
        let mut iterator: usize = 1;
        while iterator < args.len() && !intersection.is_empty() {
            match search_in_slot_non_mutable(hashslots, &args[iterator]) {
                Ok(another_set) => intersection.retain(|&a| another_set.contains(a)),
                Err(_) => intersection.clear(),
            };
            iterator += 1;
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_bulk_strings_array_with_references(&intersection))
    }

    //Returns all the members of the set value stored at key.
    pub fn smember(
        hashslots: &HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = search_in_slot_non_mutable(hashslots, &args[0])?;
        let members: Vec<&String> = set1.iter().collect();

        let serializer = Serializer::new();
        Ok(serializer.serialize_bulk_strings_array_with_references(&members))
    }

    //Returns the set cardinality (number of elements) of the set stored at key.
    pub fn scard(
        hashslots: &HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 1 {
            return Err(CommandError::InvalidArrayStringSize);
        }

        let serializer = Serializer::new();

        match search_in_slot_non_mutable(hashslots, &args[0]) {
            Ok(val) => Ok(serializer.serialize_integer_from_usize(&val.len())),
            Err(_) => Ok(serializer.serialize_integer_from_usize(&0)),
        }
    }
    //Returns the members of the set resulting from the union of all the given sets.
    pub fn sunion(
        hashslots: &mut HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = match search_in_slot_non_mutable(hashslots, &args[0]) {
            Ok(value) => value,
            Err(_) => &HashSet::new(),
        };
        let mut union: Vec<&String> = set1.iter().collect();

        let mut iterator: usize = 1;
        while iterator < args.len() && !union.is_empty() {
            if let Ok(set) = search_in_slot_non_mutable(hashslots, &args[iterator]) {
                for element in set {
                    if !union.contains(&element) {
                        union.push(element);
                    }
                }
            };
            iterator += 1;
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_bulk_strings_array_with_references(&union))
    }

    //Returns the members of the set resulting from the intersection of all the given sets.
    //Keys that do not exist are considered to be empty sets.
    pub fn sdiff(
        hashslots: &mut HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = match search_in_slot_non_mutable(hashslots, &args[0]) {
            Ok(value) => value,
            Err(_) => &HashSet::new(),
        };
        let mut diff: Vec<&String> = set1.iter().collect();

        let mut iterator: usize = 1;
        while iterator < args.len() && !diff.is_empty() {
            let another_set = match search_in_slot_non_mutable(hashslots, &args[iterator]) {
                Ok(value) => value,
                Err(_) => &HashSet::new(),
            };
            let mut vec_iter = 0;
            while vec_iter < diff.len() {
                if another_set.contains(diff[vec_iter]) {
                    diff.remove(vec_iter);
                } else {
                    vec_iter += 1;
                }
            }
            iterator += 1;
        }
        let serializer = Serializer::new();
        Ok(serializer.serialize_bulk_strings_array_with_references(&diff))
    }

    //Returns if member is a member of the set stored at key.
    pub fn sismember(
        hashslots: &HashMap<String, HashData>,
        args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        let serializer = Serializer::new();
        if args.len() != 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let set1 = match search_in_slot_non_mutable(hashslots, &args[0]) {
            Ok(val) => val,
            Err(_) => return Ok(serializer.serialize_integer_from_usize(&0)),
        };
        match set1.contains(&args[1]) {
            true => Ok(serializer.serialize_integer_from_usize(&1)),
            false => Ok(serializer.serialize_integer_from_usize(&0)),
        }
    }

    //Move member from the set at source to the set at destination.
    //This operation is atomic. In every given moment the element will appear to be a member of source or destination for other clients.
    pub fn smove(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() != 3 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let source = args.remove(0);
        let dest = args.remove(0);
        let value = args.remove(0);
        let serializer = Serializer::new();
        match search_in_slot(hashslots, &source) {
            Ok(set) => match set.remove(&value) {
                true => (),
                false => return Ok(serializer.serialize_integer_from_usize(&0)),
            },
            Err(_) => return Ok(serializer.serialize_integer_from_usize(&0)),
        };

        let args_for_move = vec![dest, value];
        let _ = sadd(hashslots, args_for_move);

        Ok(serializer.serialize_integer_from_usize(&1))
    }

    //Remove the specified members from the set stored at key. Specified members that are not a member of this set are ignored.
    //If key does not exist, it is treated as an empty set and this command returns 0.
    pub fn srem(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.len() < 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let source = args.remove(0);
        let serializer = Serializer::new();
        let set1 = match search_in_slot(hashslots, &source) {
            Ok(set) => set,
            Err(err) => match err {
                CommandError::InvalidType => return Err(CommandError::InvalidType),
                _ => return Ok(serializer.serialize_integer_from_usize(&0)),
            },
        };

        let mut counter: usize = 0;
        for value in args {
            if set1.remove(&value) {
                counter += 1
            };
        }

        Ok(serializer.serialize_integer_from_usize(&counter))
    }

    //Removes and returns one or more random members from the set value store at key.
    //By default, the command pops a single member from the set.
    //When provided with the optional count argument, the reply will consist of up to count members, depending on the set's cardinality.
    pub fn spop(
        hashslots: &mut HashMap<String, HashData>,
        mut args: Vec<String>,
    ) -> Result<Vec<u8>, CommandError> {
        if args.is_empty() || args.len() > 2 {
            return Err(CommandError::InvalidArrayStringSize);
        }
        let key = args.remove(0);
        let mut counter: (bool, usize) =
            match args.first().unwrap_or(&"-1".to_string()).parse::<usize>() {
                Ok(val) => (true, val),
                Err(_) => (false, 1),
            };
        let serializer = Serializer::new();
        let set = match search_in_slot(hashslots, &key) {
            Ok(set) => set,
            Err(_) => return Ok(serializer.serialize_null_bulk_string_value()),
        };
        let mut values_poped: Vec<String> = Vec::new();
        let mut set_iterator = set.iter();
        while counter.1 > 0 {
            match set_iterator.next() {
                Some(val) => {
                    values_poped.push(val.to_string());
                    counter.1 -= 1;
                }
                None => counter.1 = 0,
            };
        }
        for val in &values_poped {
            set.remove(val);
        }
        match counter.0 {
            true => Ok(serializer.serialize_bulk_strings_array(&values_poped)),
            false => match values_poped.is_empty() {
                true => Ok(serializer.serialize_null_bulk_string_value()),
                false => Ok(serializer.serialize_bulk_string(&values_poped[0])),
            },
        }
    }
}
/*
#[cfg(test)]
mod test {
    use std::{collections::{HashMap, HashSet}};

    use crate::commands::errors::CommandError;
    use hashdata::HashData;

    use super::set::*;

    #[test]
    fn test01_add_elements_inexistent_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
        ];
        let result = sadd(&mut hashslots, elements)?;
        let mut expected_set = HashSet::new();
        expected_set.insert("pala".to_string());
        expected_set.insert("martillo".to_string());
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":2\r\n", result);
        assert_eq!(
            hashslots.get_mut(&"herramientas".to_string()),
            Some(&mut HashData::Set(expected_set))
        );

        Ok(())
    }

    #[test]
    fn test02_add_elements_existent_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
        ];
        let _ = sadd(&mut hashslots, elements)?;

        let elements_2: Vec<String> = vec![
            "herramientas".to_string(), //key
            "llave_allen".to_string(),
        ];

        let mut expected_set = HashSet::new();
        expected_set.insert("pala".to_string());
        expected_set.insert("martillo".to_string());
        expected_set.insert("llave_allen".to_string());

        let result = sadd(&mut hashslots, elements_2)?;

        let result = String::from_utf8_lossy(&result);

        assert_eq!(":1\r\n", result);
        assert_eq!(
            hashslots.get_mut(&"herramientas".to_string()),
            Some(&mut HashData::Set(expected_set))
        );

        Ok(())
    }

    #[test]
    fn test03_sinter_with_one_sets() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["herramientas_1".to_string()];
        let result = sinter(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*4\r\n"));
        assert!(result_as_string.contains("$8\r\nmartillo\r\n"));
        assert!(result_as_string.contains("$11\r\nllave_allen\r\n"));
        assert!(result_as_string.contains("$4\r\npala\r\n"));
        assert!(result_as_string.contains("$5\r\npinza\r\n"));

        Ok(())
    }

    #[test]
    fn test04_sinter_with_two_sets() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(),
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec!["herramientas_1".to_string(), "herramientas_2".to_string()];
        let result = sinter(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*2\r\n"));
        assert!(result_as_string.contains("$8\r\nmartillo\r\n"));
        assert!(result_as_string.contains("$11\r\nllave_allen\r\n"));

        Ok(())
    }

    #[test]
    fn test05_sinter_with_three_sets() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(),
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let elements_3: Vec<String> = vec![
            "herramientas_3".to_string(), //key
            "llave_inglesa".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);
        let _ = sadd(&mut hashslots, elements_3);

        let args: Vec<String> = vec![
            "herramientas_1".to_string(),
            "herramientas_2".to_string(),
            "herramientas_3".to_string(),
        ];
        let result = sinter(&mut hashslots, args)?;
        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*1\r\n"));
        assert!(result_as_string.contains("$11\r\nllave_allen\r\n"));

        Ok(())
    }

    #[test]
    fn test06_sinter_with_not_matching_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(),
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let elements_3: Vec<String> = vec![
            "herramientas_3".to_string(), //key
            "llave_inglesa".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);
        let _ = sadd(&mut hashslots, elements_3);

        let args: Vec<String> = vec![
            "herramientas_1".to_string(),
            "herramientas_2".to_string(),
            "herramientas_3".to_string(),
        ];
        let result = sinter(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_as_string, "*0\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test07_sinter_with_an_inexistent_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "herramientas_1".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
            "pinza".to_string(),
            "llave_allen".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "herramientas_2".to_string(), //key
            "martillo".to_string(),
            "tuerca".to_string(),
            "llave_allen".to_string(),
            "tornillo".to_string(),
            "tarugo".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec![
            "herramientas_1".to_string(),
            "herramientas_2".to_string(),
            "herramientas_3".to_string(),
        ];
        let result = sinter(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_as_string, "*0\r\n".to_string());

        Ok(())
    }

    #[test]
    fn test08_smembers() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string()];
        let result = smember(&hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*4\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(result_as_string.contains("$7\r\nRayuela\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test09_scard_with_existent_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements: Vec<String> = vec![
            "herramientas".to_string(), //key
            "pala".to_string(),
            "martillo".to_string(),
            "llave_allen".to_string(),
            "pinza".to_string(),
        ];
        let _ = sadd(&mut hashslots, elements)?;

        let result = scard(&hashslots, vec!["herramientas".to_string()])?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":4\r\n", result);

        Ok(())
    }

    #[test]
    fn test09_scard_with_inexistent_key() -> Result<(), CommandError> {
        let hashslots = HashMap::new();

        let result = scard(&hashslots, vec!["herramientas".to_string()])?;
        let result = String::from_utf8_lossy(&result);

        assert_eq!(":0\r\n", result);

        Ok(())
    }

    #[test]
    fn test10_sunion_with_two_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "JuegosDelHambre".to_string(),
            "ElJuegoInfinito".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec!["books_1".to_string(), "books_2".to_string()];
        let result = sunion(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*6\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(result_as_string.contains("$7\r\nRayuela\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));
        assert!(result_as_string.contains("$15\r\nJuegosDelHambre\r\n"));
        assert!(result_as_string.contains("$15\r\nElJuegoInfinito\r\n"));

        Ok(())
    }

    #[test]
    fn test11_sunion_with_two_keys_with_repeated_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "JuegosDelHambre".to_string(),
            "ElJuegoInfinito".to_string(),
            "Rayuela".to_string(),
            "GameOfThrones".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec!["books_1".to_string(), "books_2".to_string()];
        let result = sunion(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*6\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(result_as_string.contains("$7\r\nRayuela\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));
        assert!(result_as_string.contains("$15\r\nJuegosDelHambre\r\n"));
        assert!(result_as_string.contains("$15\r\nElJuegoInfinito\r\n"));

        Ok(())
    }

    #[test]
    fn test12_sunion_with_one_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books_1".to_string()];
        let result = sunion(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*2\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));

        Ok(())
    }

    #[test]
    fn test13_sunion_with_three_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "JuegosDelHambre".to_string(),
            "ElJuegoInfinito".to_string(),
            "Rayuela".to_string(),
            "GameOfThrones".to_string(),
        ];

        let elements_3: Vec<String> = vec![
            "books_3".to_string(),
            "ElJuegoInfinito".to_string(),
            "ElPsicoanalista".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);
        let _ = sadd(&mut hashslots, elements_3);

        let args: Vec<String> = vec![
            "books_1".to_string(),
            "books_2".to_string(),
            "books_3".to_string(),
        ];
        let result = sunion(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*7\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(result_as_string.contains("$7\r\nRayuela\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));
        assert!(result_as_string.contains("$15\r\nJuegosDelHambre\r\n"));
        assert!(result_as_string.contains("$15\r\nElJuegoInfinito\r\n"));
        assert!(result_as_string.contains("$15\r\nElPsicoanalista\r\n"));

        Ok(())
    }

    #[test]
    fn test14_sdiff_with_two_keys_with_no_repeated_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "JuegosDelHambre".to_string(),
            "ElJuegoInfinito".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec!["books_1".to_string(), "books_2".to_string()];
        let result = sdiff(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*4\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(result_as_string.contains("$7\r\nRayuela\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test15_sdiff_with_two_keys_with_repeated_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "JuegosDelHambre".to_string(),
            "ElJuegoInfinito".to_string(),
            "Rayuela".to_string(),
            "GameOfThrones".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec!["books_1".to_string(), "books_2".to_string()];
        let result = sdiff(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*2\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test16_sdiff_with_one_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books_1".to_string()];
        let result = sdiff(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*2\r\n"));
        assert!(result_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(result_as_string.contains("$13\r\nGameOfThrones\r\n"));

        Ok(())
    }

    #[test]
    fn test17_sdiff_with_no_repeated_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "JuegosDelHambre".to_string(),
            "ElJuegoInfinito".to_string(),
            "GameOfThrones".to_string(),
        ];

        let elements_3: Vec<String> = vec![
            "books_3".to_string(), //key
            "Rayuela".to_string(),
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);
        let _ = sadd(&mut hashslots, elements_3);

        let args: Vec<String> = vec![
            "books_1".to_string(),
            "books_2".to_string(),
            "books_3".to_string(),
        ];
        let result = sdiff(&mut hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert!(result_as_string.contains("*1\r\n"));
        assert!(result_as_string.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test18_sismember_return_true_integer_1() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string(), "HarryPotter".to_string()];
        let result = sismember(&hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!(result_as_string, ":1\r\n");
        Ok(())
    }

    #[test]
    fn test19_sismember_return_false_integer_0() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string(), "ElJuegoInfinito".to_string()];
        let result = sismember(&hashslots, args)?;

        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!(result_as_string, ":0\r\n");
        Ok(())
    }

    #[test]
    fn test20_smove_with_two_existing_keys() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec![
            "books_1".to_string(),
            "books_2".to_string(),
            "HarryPotter".to_string(),
        ];
        let result = smove(&mut hashslots, args)?;
        let result_of_move = String::from_utf8_lossy(&result);

        let result = smember(&hashslots, vec!["books_1".to_string()])?;
        let members_of_source_key = String::from_utf8_lossy(&result);
        let result = smember(&hashslots, vec!["books_2".to_string()])?;
        let members_of_dest_key = String::from_utf8_lossy(&result);

        assert_eq!(":1\r\n", result_of_move);
        assert!(members_of_source_key.contains("*1\r\n"));
        assert!(members_of_source_key.contains("$13\r\nGameOfThrones\r\n"));
        assert!(members_of_dest_key.contains("*3\r\n"));
        assert!(members_of_dest_key.contains("$11\r\nHarryPotter\r\n"));
        assert!(members_of_dest_key.contains("$7\r\nRayuela\r\n"));
        assert!(members_of_dest_key.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test21_smove_with_non_existing_key() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec![
            "books_4".to_string(),
            "books_2".to_string(),
            "HarryPotter".to_string(),
        ];
        let result = smove(&mut hashslots, args)?;
        let result_of_move = String::from_utf8_lossy(&result);

        assert_eq!(":0\r\n", result_of_move);

        Ok(())
    }

    #[test]
    fn test22_smove_with_source_containing_value() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books_1".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
        ];

        let elements_2: Vec<String> = vec![
            "books_2".to_string(), //key
            "Rayuela".to_string(),
            "HarryPotter".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);
        let _ = sadd(&mut hashslots, elements_2);

        let args: Vec<String> = vec![
            "books_1".to_string(),
            "books_2".to_string(),
            "HarryPotter".to_string(),
        ];
        let result = smove(&mut hashslots, args)?;
        let result_of_move = String::from_utf8_lossy(&result);

        let result = smember(&hashslots, vec!["books_1".to_string()])?;
        let members_of_source_key = String::from_utf8_lossy(&result);
        let result = smember(&hashslots, vec!["books_2".to_string()])?;
        let members_of_dest_key = String::from_utf8_lossy(&result);

        assert_eq!(":1\r\n", result_of_move);
        assert!(members_of_source_key.contains("*1\r\n"));
        assert!(members_of_source_key.contains("$13\r\nGameOfThrones\r\n"));
        assert!(members_of_dest_key.contains("*3\r\n"));
        assert!(members_of_dest_key.contains("$11\r\nHarryPotter\r\n"));
        assert!(members_of_dest_key.contains("$7\r\nRayuela\r\n"));
        assert!(members_of_dest_key.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test23_srem_removes_1_value() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string(), "Rayuela".to_string()];
        let result = srem(&mut hashslots, args)?;
        let result_of_rem = String::from_utf8_lossy(&result);

        let result = smember(&hashslots, vec!["books".to_string()])?;
        let members_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_of_rem, ":1\r\n");
        assert!(members_as_string.contains("*3\r\n"));
        assert!(members_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(members_as_string.contains("$13\r\nGameOfThrones\r\n"));
        assert!(members_as_string.contains("$11\r\nElEternauta\r\n"));

        Ok(())
    }

    #[test]
    fn test24_srem_removes_3_values() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec![
            "books".to_string(),
            "Rayuela".to_string(),
            "GameOfThrones".to_string(),
            "ElEternauta".to_string(),
        ];
        let result = srem(&mut hashslots, args)?;
        let result_of_rem = String::from_utf8_lossy(&result);

        let result = smember(&hashslots, vec!["books".to_string()])?;
        let members_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_of_rem, ":3\r\n");
        assert!(members_as_string.contains("*1\r\n"));
        assert!(members_as_string.contains("$11\r\nHarryPotter\r\n"));

        Ok(())
    }

    #[test]
    fn test25_srem_removes_a_non_existent_value() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec![
            "books".to_string(),
            "Rayuela".to_string(),
            "JuegosDelHambre".to_string(),
            "ElEternauta".to_string(),
        ];
        let result = srem(&mut hashslots, args)?;
        let result_of_rem = String::from_utf8_lossy(&result);

        let result = smember(&hashslots, vec!["books".to_string()])?;
        let members_as_string = String::from_utf8_lossy(&result);
        assert_eq!(result_of_rem, ":2\r\n");
        assert!(members_as_string.contains("*2\r\n"));
        assert!(members_as_string.contains("$11\r\nHarryPotter\r\n"));
        assert!(members_as_string.contains("$13\r\nGameOfThrones\r\n"));

        Ok(())
    }

    #[test]
    fn test26_spop_without_count_arg() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string()];
        let _ = spop(&mut hashslots, args)?;

        let result = scard(&hashslots, vec!["books".to_string()])?;
        let new_cardinality_of_set = String::from_utf8_lossy(&result);
        assert_eq!(new_cardinality_of_set, ":3\r\n");

        Ok(())
    }

    #[test]
    fn test27_spop_with_count_arg() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string(), "2".to_string()];
        let _ = spop(&mut hashslots, args)?;

        let result = scard(&hashslots, vec!["books".to_string()])?;
        let new_cardinality_of_set = String::from_utf8_lossy(&result);
        assert_eq!(new_cardinality_of_set, ":2\r\n");

        Ok(())
    }

    #[test]
    fn test28_spop_with_count_zero() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let elements_1: Vec<String> = vec![
            "books".to_string(), //key
            "HarryPotter".to_string(),
            "GameOfThrones".to_string(),
            "Rayuela".to_string(),
            "ElEternauta".to_string(),
        ];

        let _ = sadd(&mut hashslots, elements_1);

        let args: Vec<String> = vec!["books".to_string(), "0".to_string()];
        let _ = spop(&mut hashslots, args)?;

        let result = scard(&hashslots, vec!["books".to_string()])?;
        let new_cardinality_of_set = String::from_utf8_lossy(&result);
        assert_eq!(new_cardinality_of_set, ":4\r\n");

        Ok(())
    }

    #[test]
    fn test_29_spop_without_existing_key_returns_null() -> Result<(), CommandError> {
        let mut hashslots = HashMap::new();
        let args = vec!["books".to_string()];
        let result = spop(&mut hashslots, args)?;
        let result_as_string = String::from_utf8_lossy(&result);

        assert_eq!("$-1\r\n", result_as_string);
        Ok(())
    }
}
 */
