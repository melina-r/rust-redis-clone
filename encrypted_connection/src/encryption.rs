use aes_gcm::aead::{Aead, KeyInit, OsRng, rand_core::RngCore};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use dotenvy::dotenv;
use std::env;
use std::error::Error;

pub fn encrypt_message(message: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let key_bytes = load_encryption_key().map_err(|e| e.to_string())?;
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);

    let cipher = Aes256Gcm::new(key);

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher.encrypt(nonce, message).map_err(|e| {
        println!("Error al encriptar el mensaje: {}", e);
        e.to_string()
    })?;

    let mut result = nonce_bytes.to_vec();
    result.extend(ciphertext);
    Ok(result)
}

pub fn decrypt_message(encrypted: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    if encrypted.len() < 12 {
        return Err("mensaje demasiado corto".into());
    }

    let (nonce_bytes, ciphertext) = encrypted.split_at(12);

    let key_bytes = load_encryption_key().map_err(|e| {
        println!("Error al cargar la clave de encriptación: {}", e);
        e.to_string()
    })?;
    let key = Key::<Aes256Gcm>::from_slice(&key_bytes);

    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher.decrypt(nonce, ciphertext).map_err(|e| {
        println!("Error al desencriptar el mensaje: {}", e);
        e.to_string()
    })?;
    Ok(plaintext)
}

pub fn load_encryption_key() -> Result<[u8; 32], String> {
    dotenv().ok();

    let key_str =
        env::var("ENCRYPTION_KEY").map_err(|_| "ENCRYPTION_KEY no definida en .env".to_string())?;

    let key_bytes = key_str.as_bytes();

    if key_bytes.len() != 32 {
        return Err("La clave debe tener exactamente 32 bytes".to_string());
    }

    let mut key_array = [0u8; 32];
    key_array.copy_from_slice(key_bytes);
    Ok(key_array)
}
