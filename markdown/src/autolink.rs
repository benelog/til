//! Autolinks: `<https://example.com>` and `<me@example.com>`, and GFM's bare URLs and addresses.

use crate::inline::Inlines;
use crate::inline::Kind;
use crate::reader::BlockReader;
use crate::tables;
use crate::util::Line;
use crate::util::NONE;
use crate::util::Seg;
use crate::util::is_alnum;
use crate::util::is_punct;

fn class(table: &[u8; 256], c: u8) -> u8 {
    table.get(c as usize).copied().unwrap_or(0)
}

/// Where a host name's label that starts at `i` ends: up to 63 letters, digits and hyphens, with no hyphen at
/// either end.
fn domain_label(line: Line, i: usize) -> Option<usize> {
    if !line.at(i).map(is_alnum).unwrap_or(false) {
        return None;
    }
    let mut end = i + 1;
    let mut j = i + 1;
    while j < i + 63 {
        match line.at(j) {
            Some(c) if is_alnum(c) => end = j + 1,
            Some(b'-') => {}
            _ => break,
        }
        j += 1;
    }
    Some(end)
}

/// Where the email address that `line` starts with ends, and where its local part ends, which is all there is
/// if no `@` and host name follow it.
fn email(line: Line) -> (Option<usize>, usize) {
    let mut i = 0usize;
    while line.at(i).map(|c| class(&tables::EMAIL_LOCAL, c) & 1 == 1).unwrap_or(false) {
        i += 1;
    }
    let local = i;
    if i == 0 || line.at(i) != Some(b'@') {
        return (None, local);
    }
    let mut end = match domain_label(line, i + 1) {
        Some(end) => end,
        None => return (None, local),
    };
    while line.at(end) == Some(b'.') {
        match domain_label(line, end + 1) {
            Some(next) => end = next,
            None => break,
        }
    }
    (Some(end), local)
}

/// Where the URL that `line` starts with ends: a scheme of 2 to 32 characters, a colon, and what follows up to
/// white space, `<` or `>`.
fn url(line: Line) -> Option<usize> {
    if !line.at(0).map(|c| class(&tables::URL_CLASS, c) & 7 == 7).unwrap_or(false) {
        return None;
    }
    let mut i = 1usize;
    while line.at(i).map(|c| class(&tables::URL_CLASS, c) & 4 == 4).unwrap_or(false) {
        i += 1;
    }
    if i == 1 || i > 33 || line.at(i) != Some(b':') {
        return None;
    }
    i += 1;
    while line.at(i).map(|c| class(&tables::URL_CLASS, c) & 1 == 1).unwrap_or(false) {
        i += 1;
    }
    Some(i)
}

/// Reads an autolink in angle brackets at the reader's position, which is at a `<`.
pub fn angle(inlines: &mut Inlines, block: &mut BlockReader) -> usize {
    let line = match block.peek_line() {
        Some(line) => line,
        None => return NONE,
    };
    let inner = line.from(1);
    let (stop, is_email) = match email(inner).0 {
        Some(stop) => (stop, true),
        None => match url(inner) {
            Some(stop) => (stop, false),
            None => return NONE,
        },
    };
    let stop = stop + 1;
    if line.at(stop) != Some(b'>') {
        return NONE;
    }
    let pos = block.pos();
    let node = inlines.add(Kind::AutoLink, Seg::new(pos.start + 1, pos.start + stop));
    if let Some(n) = inlines.nodes.get_mut(node) {
        n.flag = is_email;
    }
    block.advance(stop + 1);
    node
}

/// A bare URL or address found in text.
pub struct Bare {
    /// 1 if a space or one of `*_~(` comes before it, which stays text.
    pub skip: usize,
    pub length: usize,
    pub email: bool,
    pub www: bool,
}

fn is_host_char(c: u8) -> bool {
    is_alnum(c) || matches!(c, b'-' | b'@' | b':' | b'%' | b'.' | b'_' | b'+' | b'~' | b'#' | b'=')
}

fn is_path_char(c: u8, dollar: bool) -> bool {
    if c == b'$' {
        return dollar;
    }
    if is_host_char(c) {
        return true;
    }
    match c {
        b'!' | b'?' | b'&' | b'/' | b'(' | b')' | b';' | b',' | b'\'' | b'"' | b'>' => true,
        b'^' | b'{' | b'}' | b'[' | b']' | b'`' => true,
        _ => false,
    }
}

/// Where the URL ends whose host starts at `from`: a host that ends in a dot and lower-case letters, a port if
/// `port` allows one, and a path.
fn web_url(line: Line, from: usize, port: bool) -> Option<usize> {
    let mut run = 0usize;
    while run < 257 && line.at(from + run).map(is_host_char).unwrap_or(false) {
        run += 1;
    }
    let mut k = if run > 256 { 256 } else { run };
    let mut end = NONE;
    while k >= 1 {
        if line.at(from + k) == Some(b'.') && line.at(from + k + 1).map(|c| c.is_ascii_lowercase()).unwrap_or(false) {
            end = from + k + 1;
            break;
        }
        k -= 1;
    }
    if end == NONE {
        return None;
    }
    while line.at(end).map(|c| c.is_ascii_lowercase()).unwrap_or(false) {
        end += 1;
    }
    if port && line.at(end) == Some(b':') && line.at(end + 1).map(|c| c.is_ascii_digit()).unwrap_or(false) {
        end += 1;
        while line.at(end).map(|c| c.is_ascii_digit()).unwrap_or(false) {
            end += 1;
        }
    }
    if matches!(line.at(end), Some(b'/') | Some(b'#') | Some(b'?')) {
        end += 1;
        while line.at(end).map(|c| is_path_char(c, port)).unwrap_or(false) {
            end += 1;
        }
    }
    Some(end)
}

/// Takes a dot, unmatched closing parentheses or what looks like a character reference off the end of a URL.
fn trim_url(line: Line, end: usize) -> usize {
    let last = match end.checked_sub(1).and_then(|i| line.at(i)) {
        Some(last) => last,
        None => return end,
    };
    if last == b'.' {
        return end - 1;
    }
    if last == b')' {
        let mut closing = 0i64;
        let mut i = 0usize;
        while i < end {
            match line.at(i) {
                Some(b')') => closing += 1,
                Some(b'(') => closing -= 1,
                _ => {}
            }
            i += 1;
        }
        if closing > 0 {
            return end.saturating_sub(closing as usize);
        }
        return end;
    }
    if last == b';' && end >= 2 {
        let mut i = end - 2;
        while i > 0 && line.at(i).map(is_alnum).unwrap_or(false) {
            i -= 1;
        }
        if i != end - 2 && line.at(i) == Some(b'&') {
            return i;
        }
    }
    end
}

/// Finds a bare URL or address at the reader's position. `no_email_before` is where a run of an address's
/// characters ends that is known to hold no address.
pub fn bare(block: &BlockReader, no_email_before: &mut usize) -> Option<Bare> {
    let whole = block.peek_line()?;
    let first = whole.at(0)?;
    let skip = if matches!(first, b' ' | b'*' | b'_' | b'~' | b'(') { 1usize } else { 0usize };
    let line = whole.from(skip);
    let mut end: Option<usize> = None;
    let mut www = false;
    let mut is_email = false;
    if line.starts_with(b"http:") || line.starts_with(b"https:") || line.starts_with(b"ftp:") {
        let scheme = if line.starts_with(b"https:") {
            5usize
        } else if line.starts_with(b"http:") {
            4usize
        } else {
            3usize
        };
        if line.from(scheme).starts_with(b"://") {
            end = web_url(line, scheme + 3, true);
        }
    }
    if end.is_none() && line.starts_with(b"www.") {
        end = web_url(line, 4, false);
        www = true;
    }
    let mut end = match end {
        Some(end) => trim_url(line, end),
        None => {
            if line.at(0).map(is_punct).unwrap_or(false) {
                return None;
            }
            let at = block.pos().start + skip;
            if at < *no_email_before {
                return None;
            }
            is_email = true;
            let (stop, local) = email(line);
            let stop = match stop {
                Some(stop) => stop,
                None => {
                    *no_email_before = at + local;
                    return None;
                }
            };
            // The host name needs a dot before its last character.
            let mut dotted = false;
            let mut i = local;
            while i + 1 < stop {
                if line.at(i) == Some(b'.') {
                    dotted = true;
                    break;
                }
                i += 1;
            }
            if !dotted || matches!(line.at(stop), Some(b'-') | Some(b'_')) {
                *no_email_before = at + local;
                return None;
            }
            stop
        }
    };
    // Punctuation at the end belongs to the sentence.
    while end > 1 {
        match line.at(end - 1) {
            Some(b'?') | Some(b'!') | Some(b'.') | Some(b',') => end -= 1,
            Some(b':') | Some(b'*') | Some(b'_') | Some(b'~') => end -= 1,
            _ => break,
        }
    }
    if end == 0 {
        return None;
    }
    Some(Bare { skip, length: end, email: is_email, www })
}
