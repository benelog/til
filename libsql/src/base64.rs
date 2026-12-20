//! Base64 in the standard alphabet, for BLOB values. Hrana's servers write it without padding and read it either way.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn symbol(index: u32) -> char {
    match ALPHABET.get((index & 63) as usize) {
        Some(byte) => *byte as char,
        None => 'A',
    }
}

pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 3 * 4 + 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0) as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let word = (b0 << 16) | (b1 << 8) | b2;
        out.push(symbol(word >> 18));
        out.push(symbol(word >> 12));
        if chunk.len() > 1 {
            out.push(symbol(word >> 6));
        }
        if chunk.len() > 2 {
            out.push(symbol(word));
        }
    }
    out
}

fn value_of(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'a'..=b'z' => Some((byte - b'a') as u32 + 26),
        b'0'..=b'9' => Some((byte - b'0') as u32 + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

/// Decodes with or without padding; `None` for a byte outside the alphabet or a length that no bytes encode to.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let trimmed = text.trim_end_matches('=').as_bytes();
    if trimmed.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(trimmed.len() / 4 * 3 + 3);
    for chunk in trimmed.chunks(4) {
        let mut word = 0u32;
        for i in 0..4 {
            let bits = match chunk.get(i) {
                Some(byte) => value_of(*byte)?,
                None => 0,
            };
            word = (word << 6) | bits;
        }
        out.push((word >> 16) as u8);
        if chunk.len() > 2 {
            out.push(((word >> 8) & 0xff) as u8);
        }
        if chunk.len() > 3 {
            out.push((word & 0xff) as u8);
        }
    }
    Some(out)
}
