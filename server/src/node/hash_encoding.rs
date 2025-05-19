
pub mod redis_hash_encoding {
    const SLOTS_CANT: u16 = 16384; 


    fn crc16(data: &[u8]) -> u16 {
        let mut crc: u16 = 0;

        for &byte in data {
            crc ^= (byte as u16) << 8;
            for _ in 0..8 {
                if (crc & 0x8000) != 0 {
                    crc = (crc << 1) ^ 0x1021;
                } else {
                    crc <<= 1;
                }
            }
        }

        crc
    }

    pub fn hash_slot(key: &str) -> u16 {
        if let Some(start) = key.find('{') {
            if let Some(end_offset) = key[start + 1..].find('}') {
                let end = start + 1 + end_offset;
                if end != start + 1 {
                    let hash_key = &key[start + 1..end];
                    return crc16(hash_key.as_bytes()) % SLOTS_CANT;
                }
            }
        }

        crc16(key.as_bytes()) % SLOTS_CANT
    }
}

