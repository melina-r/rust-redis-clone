use std::fs::File;
use std::io::{self, Read, Write};

/// Escribe el contenido proporcionado en el archivo especificado en `config.txt`.
/// Si el archivo no existe, lo crea.
pub fn write_to_file(content: &str) -> io::Result<()> {
    let file_path = get_file_path_from_config()?;
    let mut file = File::create(file_path)?;
    file.write_all(content.as_bytes())?;
    Ok(())
}

/// Lee el contenido del archivo especificado en `config.txt`.
pub fn read_from_file() -> io::Result<String> {
    let file_path = get_file_path_from_config()?;
    let mut file = File::open(file_path)?;
    let mut content = String::new();
    file.read_to_string(&mut content)?;
    Ok(content)
}

/// Lee la primera linea del archivo `config.txt` para obtener la ruta del archivo de destino.
fn get_file_path_from_config() -> io::Result<String> {
    let mut config_file = File::open("config.txt")?;
    let mut content = String::new();
    config_file.read_to_string(&mut content)?;
    Ok(content.lines().next().unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_write_and_read_file() {
        // Escribir en el archivo
        let test_content = "Voy a escribir en el archivo de prueba.";
        write_to_file(test_content).unwrap();

        // Leer del archivo
        let read_content = read_from_file().unwrap();
        assert_eq!(read_content, test_content);
    }
}