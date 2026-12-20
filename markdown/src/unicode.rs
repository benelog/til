//! What the renderer needs to know of Unicode: which characters are punctuation, white space, letters or
//! numbers, how case folds, and what the named character references stand for.

use crate::tables;
use crate::util::decode;

/// Whether `c` is in one of the ranges of `table`.
fn in_ranges(table: &[u32], c: u32) -> bool {
    let mut lo = 0usize;
    let mut hi = table.len() / 2;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let from = table.get(mid * 2).copied().unwrap_or(u32::MAX);
        let to = table.get(mid * 2 + 1).copied().unwrap_or(0);
        if c < from {
            hi = mid;
        } else if c > to {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

/// Whether `c` is punctuation or a symbol, which is what emphasis takes for punctuation.
pub fn is_punct(c: u32) -> bool {
    if c < 0x80 {
        return (c as u8).is_ascii_punctuation();
    }
    in_ranges(tables::PUNCT, c)
}

/// Whether `c` is Unicode white space.
pub fn is_space(c: u32) -> bool {
    match c {
        0x09..=0x0d | 0x20 | 0x85 | 0xa0 | 0x1680 | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 => true,
        _ => c >= 0x2000 && c <= 0x200a,
    }
}

/// Whether `c` is a letter or a number.
pub fn is_letter_or_number(c: u32) -> bool {
    if c < 0x80 {
        return (c as u8).is_ascii_alphanumeric();
    }
    in_ranges(tables::LETTER_NUMBER, c)
}

/// What the character reference `&name;` stands for.
pub fn entity(name: &[u8]) -> Option<&'static str> {
    let mut lo = 0usize;
    let mut hi = tables::ENTITY_NAMES.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let candidate = match tables::ENTITY_NAMES.get(mid) {
            Some(candidate) => candidate.as_bytes(),
            None => return None,
        };
        if candidate == name {
            return tables::ENTITY_CHARS.get(mid).copied();
        }
        if candidate < name {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

/// What the code point `c` folds to, if folding changes it.
fn fold_of(c: u32) -> Option<&'static str> {
    let mut lo = 0usize;
    let mut hi = tables::FOLD_FROM.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let from = tables::FOLD_FROM.get(mid).copied().unwrap_or(u32::MAX);
        if from == c {
            return tables::FOLD_TO.get(mid).copied();
        }
        if from < c {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

/// The text with Unicode's full case folding applied.
pub fn fold(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&b) = text.get(i) {
        if b < 0x80 {
            out.push(b.to_ascii_lowercase());
            i += 1;
            continue;
        }
        let (c, len) = decode(text, i);
        match fold_of(c) {
            Some(to) if len > 1 => out.extend_from_slice(to.as_bytes()),
            _ => out.extend_from_slice(crate::util::sub(text, i, i + len)),
        }
        i += len;
    }
    out
}
