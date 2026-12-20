//! Bytes, lines and segments of the source.

/// Stands for "no node" and "no position".
pub const NONE: usize = usize::MAX;

/// Whether `c` is a space, a tab or part of a line ending, which is all that goldmark takes for white space.
pub fn is_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r'
}

/// Whether `c` is ASCII punctuation.
pub fn is_punct(c: u8) -> bool {
    c.is_ascii_punctuation()
}

pub fn is_alnum(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

pub fn is_hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// Whether `bytes` holds nothing but white space.
pub fn is_blank(bytes: &[u8]) -> bool {
    for &c in bytes {
        if !is_space(c) {
            return false;
        }
    }
    true
}

/// How many columns a tab at column `pos` takes.
pub fn tab_width(pos: usize) -> usize {
    4 - pos % 4
}

/// The bytes of `src` from `start` up to `stop`, or nothing if that is no range of it.
pub fn sub(src: &[u8], start: usize, stop: usize) -> &[u8] {
    match src.get(start..stop) {
        Some(part) => part,
        None => &[],
    }
}

/// The bytes of `src` from `start` on.
pub fn tail(src: &[u8], start: usize) -> &[u8] {
    match src.get(start..) {
        Some(part) => part,
        None => &[],
    }
}

/// Where `needle` starts in `hay`.
pub fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let first = needle.first().copied().unwrap_or(0);
    let mut i = 0usize;
    while i + needle.len() <= hay.len() {
        if hay.get(i).copied() == Some(first) && tail(hay, i).starts_with(needle) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Where `c` is in `hay`.
pub fn find_byte(hay: &[u8], c: u8) -> Option<usize> {
    hay.iter().position(|&b| b == c)
}

/// Whether `hay` starts with `prefix`, letters compared without case.
pub fn starts_with_no_case(hay: &[u8], prefix: &[u8]) -> bool {
    match hay.get(..prefix.len()) {
        Some(head) => head.eq_ignore_ascii_case(prefix),
        None => false,
    }
}

/// How many bytes of white space `bytes` starts with.
pub fn left_space_len(bytes: &[u8]) -> usize {
    let mut i = 0usize;
    while let Some(&c) = bytes.get(i) {
        if !is_space(c) {
            break;
        }
        i += 1;
    }
    i
}

/// How many bytes of white space `bytes` ends with.
pub fn right_space_len(bytes: &[u8]) -> usize {
    let mut n = 0usize;
    while n < bytes.len() {
        match bytes.get(bytes.len() - 1 - n) {
            Some(&c) if is_space(c) => n += 1,
            _ => break,
        }
    }
    n
}

/// One line as a block parser sees it: `pad` spaces that stand for the rest of a tab, and then bytes of the source.
#[derive(Clone, Copy)]
pub struct Line<'a> {
    pub pad: usize,
    pub bytes: &'a [u8],
}

impl<'a> Line<'a> {
    pub fn len(&self) -> usize {
        self.pad + self.bytes.len()
    }

    /// The byte at `i`, counting the padding.
    pub fn at(&self, i: usize) -> Option<u8> {
        if i < self.pad {
            Some(b' ')
        } else {
            self.bytes.get(i - self.pad).copied()
        }
    }

    /// The line from `i` on.
    pub fn from(&self, i: usize) -> Line<'a> {
        if i <= self.pad {
            Line { pad: self.pad - i, bytes: self.bytes }
        } else {
            Line { pad: 0, bytes: tail(self.bytes, i - self.pad) }
        }
    }

    pub fn is_blank(&self) -> bool {
        is_blank(self.bytes)
    }

    pub fn starts_with(&self, prefix: &[u8]) -> bool {
        let mut i = 0usize;
        for &c in prefix {
            if self.at(i) != Some(c) {
                return false;
            }
            i += 1;
        }
        true
    }

    /// How many bytes of white space the line starts with.
    pub fn left_space_len(&self) -> usize {
        self.pad + left_space_len(self.bytes)
    }

    /// How many bytes of white space the line ends with.
    pub fn right_space_len(&self) -> usize {
        let n = right_space_len(self.bytes);
        if n == self.bytes.len() {
            self.len()
        } else {
            n
        }
    }

    /// Whether `needle` is somewhere in the line. No needle starts with a space, so the padding can't hold one.
    pub fn contains(&self, needle: &[u8]) -> bool {
        find(self.bytes, needle).is_some()
    }
}

/// The width in columns of the white space that `line` starts with, and how many bytes that is.
pub fn indent_width(line: Line, current: usize) -> (usize, usize) {
    let mut width = 0usize;
    let mut pos = 0usize;
    loop {
        match line.at(pos) {
            Some(b' ') => {
                width += 1;
                pos += 1;
            }
            Some(b'\t') => {
                width += tab_width(current + width);
                pos += 1;
            }
            _ => return (width, pos),
        }
    }
}

/// Where the line's content starts once `width` columns of indentation are taken off, and how many columns of a
/// tab are left over. `None` if the line isn't indented that far.
pub fn indent_position(line: Line, current: usize, width: usize) -> Option<(i64, usize)> {
    indent_position_padding(line, current, 0, width)
}

/// As `indent_position`, for a line whose first `padding` bytes are padding.
pub fn indent_position_padding(line: Line, current: usize, padding: usize, width: usize) -> Option<(i64, usize)> {
    if width == 0 {
        return Some((0, padding));
    }
    let mut w = 0usize;
    let mut i = 0usize;
    let mut p = padding;
    while i < line.len() {
        if p > 0 {
            p -= 1;
            w += 1;
            i += 1;
            continue;
        }
        match line.at(i) {
            Some(b'\t') if w < width => w += tab_width(current + w),
            Some(b' ') if w < width => w += 1,
            _ => break,
        }
        i += 1;
    }
    if w >= width {
        return Some((i as i64 - padding as i64, w - width));
    }
    None
}

/// Where the first byte that is no space or tab is, unless the line is blank.
pub fn first_non_space(line: Line) -> Option<usize> {
    let mut i = 0usize;
    loop {
        match line.at(i) {
            Some(b' ') | Some(b'\t') => i += 1,
            Some(b'\n') | None => return None,
            Some(_) => return Some(i),
        }
    }
}

/// A range of the source, with `pad` spaces before it.
#[derive(Clone, Copy)]
pub struct Seg {
    pub start: usize,
    pub stop: usize,
    pub pad: usize,
    /// A line of code that ends in a line feed even where the source has none.
    pub newline: bool,
}

impl Seg {
    pub fn new(start: usize, stop: usize) -> Seg {
        Seg { start, stop, pad: 0, newline: false }
    }

    pub fn padded(start: usize, stop: usize, pad: usize) -> Seg {
        Seg { start, stop, pad, newline: false }
    }

    pub fn raw<'a>(&self, src: &'a [u8]) -> &'a [u8] {
        sub(src, self.start, self.stop)
    }

    pub fn line<'a>(&self, src: &'a [u8]) -> Line<'a> {
        Line { pad: self.pad, bytes: self.raw(src) }
    }

    pub fn is_empty(&self) -> bool {
        self.start >= self.stop && self.pad == 0
    }

    pub fn with_start(&self, start: usize) -> Seg {
        Seg::padded(start, self.stop, self.pad)
    }

    pub fn with_stop(&self, stop: usize) -> Seg {
        Seg::padded(self.start, stop, self.pad)
    }

    /// From where this segment starts to where `other` starts.
    pub fn between(&self, other: Seg) -> Seg {
        Seg::padded(self.start, other.start, self.pad.saturating_sub(other.pad))
    }

    pub fn trim_right_space(&self, src: &[u8]) -> Seg {
        let bytes = self.raw(src);
        let n = right_space_len(bytes);
        if n == bytes.len() {
            return Seg::new(self.start, self.start);
        }
        Seg::padded(self.start, self.stop.saturating_sub(n), self.pad)
    }

    pub fn trim_left_space(&self, src: &[u8]) -> Seg {
        Seg::new(self.start + left_space_len(self.raw(src)), self.stop)
    }

    /// Takes up to `width` columns of white space off the front, and keeps the line's last byte.
    pub fn trim_left_space_width(&self, width: usize, src: &[u8]) -> Seg {
        let mut pad = self.pad;
        let mut left = width as i64;
        while left > 0 && pad > 0 {
            pad -= 1;
            left -= 1;
        }
        if left == 0 {
            return Seg::padded(self.start, self.stop, pad);
        }
        let mut start = self.start;
        for &c in self.raw(src) {
            if start + 1 >= self.stop || left <= 0 {
                break;
            }
            if c == b' ' {
                left -= 1;
            } else if c == b'\t' {
                left -= 4;
            } else {
                break;
            }
            start += 1;
        }
        if left < 0 {
            pad = (0 - left) as usize;
        }
        Seg::padded(start, self.stop, pad)
    }
}

/// The code point that the UTF-8 at `pos` encodes, and its length; U+FFFD and 1 where there is none.
pub fn decode(bytes: &[u8], pos: usize) -> (u32, usize) {
    let b0 = match bytes.get(pos) {
        Some(&b) => b as u32,
        None => return (0xfffd, 1),
    };
    if b0 < 0x80 {
        return (b0, 1);
    }
    let (len, first) = if b0 >= 0xf0 {
        (4usize, b0 & 0x07)
    } else if b0 >= 0xe0 {
        (3usize, b0 & 0x0f)
    } else if b0 >= 0xc0 {
        (2usize, b0 & 0x1f)
    } else {
        return (0xfffd, 1);
    };
    let mut cp = first;
    let mut i = 1usize;
    while i < len {
        match bytes.get(pos + i) {
            Some(&b) if b & 0xc0 == 0x80 => cp = (cp << 6) | (b as u32 & 0x3f),
            _ => return (0xfffd, 1),
        }
        i += 1;
    }
    (cp, len)
}

/// The code point whose encoding holds the byte at `pos`.
pub fn rune_at(bytes: &[u8], pos: usize) -> u32 {
    let mut i = pos;
    loop {
        match bytes.get(i) {
            Some(&b) if b & 0xc0 == 0x80 && i > 0 => i -= 1,
            _ => break,
        }
    }
    decode(bytes, i).0
}

/// Appends the UTF-8 of `cp`, or of U+FFFD if `cp` is no scalar value or is zero.
pub fn push_rune(out: &mut Vec<u8>, cp: u32) {
    let c = match char::from_u32(cp) {
        Some(c) if cp != 0 => c,
        _ => '\u{fffd}',
    };
    let mut buf = [0u8; 4];
    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
}
