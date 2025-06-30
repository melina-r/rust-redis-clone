pub mod writer {
    use hashdata::HashData;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};

    /// Escribe el contenido del HashMap proporcionado en el archivo especificado en la constante FILE_PATH.
    /// Si el archivo no existe, lo crea.
    pub fn write_node_hashmap_to_file(
        data: &HashMap<String, HashData>,
        path: &String,
    ) -> io::Result<()> {
        let json = serialize_to_json(data);
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        file.write_all(json.as_bytes())?;
        Ok(())
    }

    /// Serializa un `HashMap<String, HashData>` a un string JSON
    fn serialize_to_json(data: &HashMap<String, HashData>) -> String {
        let mut json = String::from("{\n");
        for (key, value) in data {
            let value_str = match value {
                HashData::Text(s) => format!("{{\"type\": \"Text\", \"value\": \"{}\"}}", s),
                HashData::List(list) => {
                    let items: Vec<String> =
                        list.iter().map(|item| format!("\"{}\"", item)).collect();
                    format!("{{\"type\": \"List\", \"value\": [{}]}}", items.join(", "))
                }
                HashData::Set(set) => {
                    let items: Vec<String> =
                        set.iter().map(|item| format!("\"{}\"", item)).collect();
                    format!("{{\"type\": \"Set\", \"value\": [{}]}}", items.join(", "))
                }
            };
            json.push_str(&format!("  \"{}\": {},\n", key, value_str));
        }
        if json.ends_with(",\n") {
            json.truncate(json.len() - 2);
        }
        json.push_str("\n}");
        json
    }

    /// Lee el contenido del archivo especificado en la constante FILE_PATH` y lo carga en un HashMap.
    /// Los valores del HashMap son de tipo HashData: String, Set List.
    pub fn read_from_file_to_node_hashmap(path: &String) -> io::Result<HashMap<String, HashData>> {
        let mut file = File::open(path)?;
        let mut content = String::new();
        file.read_to_string(&mut content)?;
        Ok(deserialize_from_json(&content))
    }

    /// Deserializa un string JSON a un `HashMap<String, HashData>`
    pub fn deserialize_from_json(json: &str) -> HashMap<String, HashData> {
        let mut map = HashMap::new();

        let cleaned = json
            .replace(['\n', '\r', ' '], "")
            .trim_matches(|c| c == '{' || c == '}')
            .to_string();

        for entry in cleaned.split("},") {
            let entry = if entry.ends_with('}') {
                entry.to_string()
            } else {
                format!("{}}}", entry)
            };

            let parts: Vec<&str> = entry.splitn(2, ":{").collect();
            if parts.len() != 2 {
                continue;
            }

            let key = parts[0].trim_matches('"');
            let content = parts[1].trim_end_matches('}');

            // Buscar tipo
            let type_index = content.find("\"type\":\"").unwrap_or(0) + 8;
            let type_end = content[type_index..].find('"').unwrap_or(0) + type_index;
            let tipo = &content[type_index..type_end];

            // Buscar valor
            let value_index = content.find("\"value\":").unwrap_or(0) + 8;
            let valor_raw = &content[value_index..];

            if let Ok(data) = match_type(tipo, valor_raw) {
                map.insert(key.to_string(), data);
            }
        }
        map
    }

    /// Hace un match para convertir el tipo de dato en un HashData
    fn match_type(tipo: &str, valor_raw: &str) -> Result<HashData, String> {
        match tipo {
            "Text" => {
                let val = valor_raw.trim_matches('"').to_string();
                Ok(HashData::Text(val))
            }
            "List" => {
                let inner = valor_raw.trim_matches(|c| c == '[' || c == ']');
                let items = if inner.is_empty() {
                    VecDeque::new()
                } else {
                    inner
                        .split(',')
                        .map(|s| s.trim_matches('"').to_string())
                        .collect::<VecDeque<_>>()
                };
                Ok(HashData::List(items))
            }
            "Set" => {
                let inner = valor_raw.trim_matches(|c| c == '[' || c == ']');
                let items = if inner.is_empty() {
                    HashSet::new()
                } else {
                    inner
                        .split(',')
                        .map(|s| s.trim_matches('"').to_string())
                        .collect::<HashSet<_>>()
                };
                Ok(HashData::Set(items))
            }
            _ => Err(format!("Tipo desconocido: {}", tipo)),
        }
    }
}

#[cfg(test)]
mod test {
    use crate::writer::*;
    use hashdata::HashData;
    use std::collections::{HashMap, HashSet, VecDeque};

    #[test]
    fn test_write_and_read_json() {
        let mut data: HashMap<String, HashData> = HashMap::new();

        data.insert("clave1".to_string(), HashData::Text("valor1".to_string()));

        data.insert(
            "clave2".to_string(),
            HashData::List(VecDeque::from(vec![
                "item1".to_string(),
                "item2".to_string(),
            ])),
        );

        let mut set = HashSet::new();
        set.insert("elemento1".to_string());
        set.insert("elemento2".to_string());
        data.insert("clave3".to_string(), HashData::Set(set));

        let path = "node.json".to_string();
        write_node_hashmap_to_file(&data, &path).unwrap();

        let read_data = read_from_file_to_node_hashmap(&path).unwrap();

        assert_eq!(data, read_data);
        std::fs::remove_file("node.json").unwrap();
    }
}
