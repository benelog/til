//! What a link's destination becomes in `href` or `src`: escaped as goldmark escapes it, and then checked and
//! written again as bluemonday does with Go's `net/url`. A URL that this refuses is not linked at all.

use crate::tables;
use crate::util::is_alnum;
use crate::util::is_hex;
use crate::util::is_punct;
use crate::util::push_rune;
use crate::util::sub;
use crate::util::tail;

/// Takes the backslash off each escaped punctuation character.
fn unescape_punctuation(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c == b'\\' {
            if let Some(&next) = text.get(i + 1) {
                if is_punct(next) {
                    out.push(next);
                    i += 2;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// The number that `digits` spell in `base`, or one past the last code point if it is larger than any.
fn number(digits: &[u8], base: u32) -> u32 {
    let mut value = 0u32;
    for &c in digits {
        let digit = match (c as char).to_digit(16) {
            Some(digit) => digit,
            None => return 0,
        };
        if digit >= base {
            return 0;
        }
        value = value.saturating_mul(base).saturating_add(digit);
        if value > 0x110000 {
            value = 0x110000;
        }
    }
    value
}

/// Where the bytes for which `class` holds end, from `i` on.
fn run(text: &[u8], i: usize, class: fn(u8) -> bool) -> usize {
    let mut j = i;
    while text.get(j).copied().map(class).unwrap_or(false) {
        j += 1;
    }
    j
}

fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

/// Reads the numeric character reference at `i`, which is at a `&`. Gives the code point, and where the
/// reference ends. `strict` is how text reads one: at most 6 hexadecimal digits, and decimal digits in base 10.
/// A destination takes any number of hexadecimal digits, and decimal digits as Go reads a number with no base,
/// where a leading zero makes it octal.
pub fn numeric_reference(text: &[u8], i: usize, strict: bool) -> Option<(u32, usize)> {
    if text.get(i + 1).copied() != Some(b'#') {
        return None;
    }
    let c = text.get(i + 2).copied()?;
    if c == b'x' || c == b'X' {
        let start = i + 3;
        let end = run(text, start, is_hex);
        if end == start || text.get(end).copied() != Some(b';') || (strict && end - start >= 7) {
            return None;
        }
        return Some((number(sub(text, start, end), 16), end + 1));
    }
    if c.is_ascii_digit() {
        let start = i + 2;
        let end = run(text, start, is_digit);
        if end - start >= 8 || text.get(end).copied() != Some(b';') {
            return None;
        }
        let digits = sub(text, start, end);
        if strict || c != b'0' {
            return Some((number(digits, 10), end + 1));
        }
        return Some((number(tail(digits, 1), 8), end + 1));
    }
    None
}

/// Reads the named character reference at `i`, which is at a `&`. Gives what it stands for, and where it ends.
pub fn named_reference(text: &[u8], i: usize) -> Option<(&'static str, usize)> {
    if text.get(i + 1).copied() == Some(b'#') {
        return None;
    }
    let end = run(text, i + 1, is_alnum);
    if end == i + 1 || text.get(end).copied() != Some(b';') {
        return None;
    }
    let chars = crate::unicode::entity(sub(text, i + 1, end))?;
    Some((chars, end + 1))
}

fn resolve_numeric(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c == b'&' {
            if let Some((cp, end)) = numeric_reference(text, i, false) {
                push_rune(&mut out, cp);
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn resolve_named(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c == b'&' {
            if let Some((chars, end)) = named_reference(text, i) {
                out.extend_from_slice(chars.as_bytes());
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

const UPPER_HEX: &[u8; 16] = b"0123456789ABCDEF";

fn push_percent(out: &mut Vec<u8>, c: u8) {
    out.push(b'%');
    out.push(UPPER_HEX.get((c >> 4) as usize).copied().unwrap_or(b'0'));
    out.push(UPPER_HEX.get((c & 15) as usize).copied().unwrap_or(b'0'));
}

/// How many bytes the UTF-8 character that starts with `c` has; 0 for a byte that starts none.
fn utf8_len(c: u8) -> usize {
    if c < 0x80 {
        1
    } else if c < 0xc2 {
        0
    } else if c < 0xe0 {
        2
    } else if c < 0xf0 {
        3
    } else if c < 0xf8 {
        4
    } else {
        0
    }
}

/// Escapes a destination as goldmark does. `resolve` first takes backslash escapes and character references
/// out of it, as for a link that is written out; an autolink's URL is taken as it stands.
pub fn escape(destination: &[u8], resolve: bool) -> Vec<u8> {
    let resolved;
    let text: &[u8] = if resolve {
        resolved = resolve_named(&resolve_numeric(&unescape_punctuation(destination)));
        &resolved
    } else {
        destination
    };
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if tables::URL_SAFE.get(c as usize).copied() == Some(1) {
            out.push(c);
            i += 1;
            continue;
        }
        // goldmark looks at the first digit only, and takes the next byte whatever it is. A NUL that gets through
        // so is written as U+FFFD, as everywhere.
        if c == b'%' && i + 2 < text.len() && text.get(i + 1).copied().map(is_hex).unwrap_or(false) {
            out.extend_from_slice(sub(text, i, i + 2));
            match text.get(i + 2).copied() {
                Some(0) | None => push_rune(&mut out, 0xfffd),
                Some(third) => out.push(third),
            }
            i += 3;
            continue;
        }
        let len = utf8_len(c);
        if len == 0 {
            out.push(c);
            i += 1;
            continue;
        }
        if c == b' ' {
            out.extend_from_slice(b"%20");
            i += 1;
            continue;
        }
        for &b in sub(text, i, i + len) {
            if is_alnum(b) || b == b'-' || b == b'_' || b == b'.' || b == b'~' {
                out.push(b);
            } else {
                push_percent(&mut out, b);
            }
        }
        i += len;
    }
    out
}

/// The parts of a URL that Go escapes each in its own way.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Path,
    Host,
    UserPassword,
    Fragment,
}

fn should_escape(c: u8, part: Part) -> bool {
    if is_alnum(c) {
        return false;
    }
    if part == Part::Host {
        match c {
            b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=' | b':' => return false,
            b'[' | b']' | b'<' | b'>' | b'"' => return false,
            _ => {}
        }
    }
    match c {
        b'-' | b'_' | b'.' | b'~' => return false,
        b'$' | b'&' | b'+' | b',' | b'/' | b':' | b';' | b'=' | b'?' | b'@' => match part {
            Part::Path => return c == b'?',
            Part::UserPassword => return c == b'@' || c == b'/' || c == b'?' || c == b':',
            Part::Fragment => return false,
            Part::Host => {}
        },
        _ => {}
    }
    if part == Part::Fragment {
        match c {
            b'!' | b'(' | b')' | b'*' => return false,
            _ => {}
        }
    }
    true
}

fn unhex(c: u8) -> u8 {
    match (c as char).to_digit(16) {
        Some(digit) => digit as u8,
        None => 0,
    }
}

/// Decodes the percent escapes of `text`. `None` if one is malformed, or the host has a byte it can't have.
fn unescape(text: &[u8], part: Part) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c == b'%' {
            let high = text.get(i + 1).copied()?;
            let low = text.get(i + 2).copied()?;
            if !is_hex(high) || !is_hex(low) {
                return None;
            }
            if part == Part::Host && unhex(high) < 8 && !(high == b'2' && low == b'5') {
                return None;
            }
            out.push((unhex(high) << 4) | unhex(low));
            i += 3;
            continue;
        }
        if part == Part::Host && c < 0x80 && should_escape(c, part) {
            return None;
        }
        out.push(c);
        i += 1;
    }
    Some(out)
}

fn escape_part(text: &[u8], part: Part) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for &c in text {
        if should_escape(c, part) {
            push_percent(&mut out, c);
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether `text` is escaped well enough for `part` to be written as it is.
fn valid_encoded(text: &[u8], part: Part) -> bool {
    for &c in text {
        match c {
            b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=' | b':' | b'@' => {}
            b'[' | b']' | b'%' => {}
            _ => {
                if should_escape(c, part) {
                    return false;
                }
            }
        }
    }
    true
}

/// `raw` as Go writes that part of a URL back: as it is if it is escaped well, and escaped anew otherwise.
fn rewrite(raw: &[u8], part: Part) -> Option<Vec<u8>> {
    let plain = unescape(raw, part)?;
    // Go leaves a path that is one asterisk alone, however it was written.
    if part == Part::Path && same(&plain, b"*") {
        return Some(plain);
    }
    if valid_encoded(raw, part) {
        return Some(raw.to_vec());
    }
    Some(escape_part(&plain, part))
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a == b
}

/// Splits `text` at the first `c`.
fn cut(text: &[u8], c: u8) -> (&[u8], Option<&[u8]>) {
    match crate::util::find_byte(text, c) {
        Some(i) => (sub(text, 0, i), Some(tail(text, i + 1))),
        None => (text, None),
    }
}

fn last_index(text: &[u8], c: u8) -> Option<usize> {
    text.iter().rposition(|&b| b == c)
}

/// The scheme of `text`, and what follows its colon. `None` if the text starts with a colon.
fn scheme(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c.is_ascii_alphabetic() {
        } else if c.is_ascii_digit() || c == b'+' || c == b'-' || c == b'.' {
            if i == 0 {
                break;
            }
        } else if c == b':' {
            if i == 0 {
                return None;
            }
            return Some((sub(text, 0, i), tail(text, i + 1)));
        } else {
            break;
        }
        i += 1;
    }
    Some((&[], text))
}

fn valid_port(port: &[u8]) -> bool {
    match port.first().copied() {
        None => true,
        Some(b':') => tail(port, 1).iter().all(|c| c.is_ascii_digit()),
        Some(_) => false,
    }
}

/// Checks a host and its port, and writes them as Go does.
fn host(text: &[u8], strict_colons: bool) -> Option<Vec<u8>> {
    // A destination's brackets are escaped before it gets here, so no IPv6 address can be told from a mistake.
    if text.contains(&b'[') || text.contains(&b']') {
        return None;
    }
    if let Some(first) = crate::util::find_byte(text, b':') {
        let colon = if strict_colons { first } else { last_index(text, b':').unwrap_or(first) };
        if !valid_port(tail(text, colon)) {
            return None;
        }
    }
    let plain = unescape(text, Part::Host)?;
    Some(escape_part(&plain, Part::Host))
}

fn valid_userinfo(text: &[u8]) -> bool {
    for &c in text {
        if is_alnum(c) {
            continue;
        }
        match c {
            b'-' | b'.' | b'_' | b':' | b'~' | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' => {}
            b';' | b'=' | b'%' | b'@' => {}
            _ => return false,
        }
    }
    true
}

/// Checks `user:password@host:port`, and writes it as Go does.
fn authority(text: &[u8], strict_colons: bool) -> Option<Vec<u8>> {
    let at = match last_index(text, b'@') {
        Some(at) => at,
        None => return host(text, strict_colons),
    };
    let host = host(tail(text, at + 1), strict_colons)?;
    let userinfo = sub(text, 0, at);
    if !valid_userinfo(userinfo) {
        return None;
    }
    let (user, password) = cut(userinfo, b':');
    let mut out = escape_part(&unescape(user, Part::UserPassword)?, Part::UserPassword);
    if let Some(password) = password {
        out.push(b':');
        out.extend_from_slice(&escape_part(&unescape(password, Part::UserPassword)?, Part::UserPassword));
    }
    out.push(b'@');
    out.extend_from_slice(&host);
    Some(out)
}

/// Whether a path's first segment has a colon, which would read as a scheme.
fn colon_in_first_segment(path: &[u8]) -> bool {
    cut(path, b'/').0.contains(&b':')
}

/// Checks a URL as bluemonday's policy for user content does, and writes it as Go's `net/url` would: only
/// `http`, `https`, `mailto` and relative URLs pass. `None` means the attribute is dropped.
pub fn sanitize(url: &[u8]) -> Option<Vec<u8>> {
    let mut url = url;
    // Go trims Unicode white space, which only a malformed escape can leave here, at the end.
    while url.len() >= 2 {
        let c = crate::util::rune_at(url, url.len() - 1);
        if c < 0x80 || !crate::unicode::is_space(c) {
            break;
        }
        let mut cut_at = url.len() - 1;
        while cut_at > 0 && url.get(cut_at).copied().map(|b| b & 0xc0 == 0x80).unwrap_or(false) {
            cut_at -= 1;
        }
        url = sub(url, 0, cut_at);
    }
    for &c in url {
        if c <= b' ' || c == 0x7f {
            return None;
        }
    }
    let (before, fragment) = cut(url, b'#');
    if same(before, b"*") {
        return finish(b"*".to_vec(), fragment, false);
    }
    let (scheme, rest) = scheme(before)?;
    let scheme = scheme.to_ascii_lowercase();
    let web = same(&scheme, b"http") || same(&scheme, b"https");
    let allowed = scheme.is_empty() || web || same(&scheme, b"mailto");
    if !allowed {
        return None;
    }
    let mut force_query = false;
    let mut query: &[u8] = &[];
    let mut rest = rest;
    if rest.last().copied() == Some(b'?') && rest.iter().filter(|&&c| c == b'?').count() == 1 {
        force_query = true;
        rest = sub(rest, 0, rest.len() - 1);
    } else {
        let (path, found) = cut(rest, b'?');
        rest = path;
        query = found.unwrap_or(&[]);
    }
    let mut out: Vec<u8> = Vec::new();
    if !scheme.is_empty() {
        out.extend_from_slice(&scheme);
        out.push(b':');
    }
    let rooted = rest.first().copied() == Some(b'/');
    if !rooted && !scheme.is_empty() && !rest.is_empty() {
        // An opaque URL, such as `mailto:me@example.com`.
        out.extend_from_slice(rest);
    } else {
        if !rooted && scheme.is_empty() && colon_in_first_segment(rest) {
            return None;
        }
        let mut path = rest;
        let mut has_host = false;
        if (!scheme.is_empty() || !rest.starts_with(b"///")) && rest.starts_with(b"//") {
            let after = tail(rest, 2);
            let (name, _) = cut(after, b'/');
            path = tail(after, name.len());
            let written = authority(name, web)?;
            has_host = !written.is_empty();
            if has_host || !path.is_empty() || !scheme.is_empty() {
                if has_host || !path.is_empty() {
                    out.extend_from_slice(b"//");
                }
                out.extend_from_slice(&written);
            }
        }
        let path = rewrite(path, Part::Path)?;
        if !path.is_empty() && path.first().copied() != Some(b'/') && has_host {
            out.push(b'/');
        }
        if out.is_empty() && colon_in_first_segment(&path) {
            out.extend_from_slice(b"./");
        }
        out.extend_from_slice(&path);
    }
    if force_query || !query.is_empty() {
        out.push(b'?');
        out.extend_from_slice(query);
    }
    finish(out, fragment, !scheme.is_empty())
}

/// Adds the fragment, and refuses a URL that comes to nothing.
fn finish(out: Vec<u8>, fragment: Option<&[u8]>, has_scheme: bool) -> Option<Vec<u8>> {
    let mut out = out;
    if let Some(fragment) = fragment {
        if !fragment.is_empty() {
            let plain = unescape(fragment, Part::Fragment)?;
            if !plain.is_empty() {
                out.push(b'#');
                if valid_encoded(fragment, Part::Fragment) {
                    out.extend_from_slice(fragment);
                } else {
                    out.extend_from_slice(&escape_part(&plain, Part::Fragment));
                }
            }
        }
    }
    if out.is_empty() && !has_scheme {
        return None;
    }
    Some(out)
}
