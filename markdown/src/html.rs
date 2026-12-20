//! Raw HTML, which is recognized so that it can be left out: the lines that start and end an HTML block, and
//! the tags inside a paragraph.

use crate::reader::BlockReader;
use crate::util::Line;
use crate::util::starts_with_no_case;

/// The tags that start an HTML block of kind 6.
const BLOCK_TAGS: &[&str] = &[
    "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center", "col", "colgroup",
    "dd", "details", "dialog", "dir", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form",
    "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend",
    "li", "link", "main", "menu", "menuitem", "meta", "nav", "noframes", "ol", "optgroup", "option", "p", "param",
    "search", "section", "summary", "table", "tbody", "td", "tfoot", "th", "thead", "title", "tr", "track", "ul",
];

/// The tags whose content is not Markdown, which start an HTML block of kind 1.
const VERBATIM_TAGS: &[&str] = &["script", "pre", "style", "textarea"];

fn in_tags(tags: &[&str], name: &[u8]) -> bool {
    for tag in tags {
        if tag.as_bytes().eq_ignore_ascii_case(name) {
            return true;
        }
    }
    false
}

fn is_name_start(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

fn is_name_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-'
}

fn is_attribute_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b':'
}

fn is_attribute_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b':' || c == b'.' || c == b'_' || c == b'-'
}

fn is_tag_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == b'\n'
}

fn is_unquoted(c: u8) -> bool {
    !(c <= 0x20 || c == b'"' || c == b'\'' || c == b'=' || c == b'<' || c == b'>' || c == b'`')
}

/// How much of a block is read at a time when a tag is looked for.
const CHUNK: usize = 64;

/// Text that a tag is looked for in: a line of a block, or what is left of a block, read as far as needed.
struct Text<'a> {
    bytes: Vec<u8>,
    more: Option<BlockReader<'a>>,
}

impl<'a> Text<'a> {
    fn of_line(line: &[u8]) -> Text<'a> {
        Text { bytes: line.to_vec(), more: None }
    }

    fn of_block(block: &BlockReader<'a>) -> Text<'a> {
        Text { bytes: Vec::new(), more: Some(*block) }
    }

    /// Reads a little more of the block. False if there is no more.
    fn grow(&mut self) -> bool {
        let reader = match self.more.as_mut() {
            Some(reader) => reader,
            None => return false,
        };
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        let mut i = 0usize;
        while i < CHUNK {
            match line.at(i) {
                Some(c) => self.bytes.push(c),
                None => break,
            }
            i += 1;
        }
        if i == 0 {
            return false;
        }
        reader.advance(i);
        true
    }

    fn at(&mut self, i: usize) -> Option<u8> {
        while i >= self.bytes.len() {
            if !self.grow() {
                return None;
            }
        }
        self.bytes.get(i).copied()
    }

    fn is(&mut self, i: usize, c: u8) -> bool {
        self.at(i) == Some(c)
    }

    /// Where the bytes for which `class` holds end, from `i` on.
    fn skip(&mut self, i: usize, class: fn(u8) -> bool) -> usize {
        let mut j = i;
        while let Some(c) = self.at(j) {
            if !class(c) {
                break;
            }
            j += 1;
        }
        j
    }
}

fn is_space_only(c: u8) -> bool {
    c == b' '
}

/// Where an attribute that starts at `i` in `text` ends: white space, a name, and a value if it has one.
fn attribute(text: &mut Text, i: usize) -> Option<usize> {
    let name = text.skip(i, is_tag_space);
    if name == i || !text.at(name).map(is_attribute_start).unwrap_or(false) {
        return None;
    }
    let end = text.skip(name, is_attribute_char);
    let mut k = text.skip(end, is_tag_space);
    if !text.is(k, b'=') {
        return Some(end);
    }
    k = text.skip(k + 1, is_tag_space);
    match text.at(k) {
        Some(quote) if quote == b'\'' || quote == b'"' => {
            let mut j = k + 1;
            loop {
                match text.at(j) {
                    Some(c) if c == quote => return Some(j + 1),
                    Some(_) => j += 1,
                    None => return Some(end),
                }
            }
        }
        Some(c) if is_unquoted(c) => Some(text.skip(k, is_unquoted)),
        _ => Some(end),
    }
}

/// Where the attributes that start at `i` end.
fn attributes(text: &mut Text, i: usize) -> usize {
    let mut j = i;
    while let Some(next) = attribute(text, j) {
        j = next;
    }
    j
}

/// The length of the open tag that `text` starts with, as far as inline HTML takes one.
fn open_tag(text: &mut Text) -> Option<usize> {
    if !text.is(0, b'<') || !text.at(1).map(is_name_start).unwrap_or(false) {
        return None;
    }
    let mut i = text.skip(2, is_name_char);
    i = attributes(text, i);
    i = tag_end_space(text, i);
    if text.is(i, b'/') {
        i += 1;
    }
    if text.is(i, b'>') {
        return Some(i + 1);
    }
    None
}

/// Skips the spaces, tabs and line endings before a tag's end.
fn tag_end_space(text: &mut Text, i: usize) -> usize {
    let mut j = i;
    loop {
        match text.at(j) {
            Some(b' ') | Some(b'\t') | Some(b'\n') => j += 1,
            Some(b'\r') if text.is(j + 1, b'\n') => j += 2,
            _ => return j,
        }
    }
}

/// The length of the closing tag that `text` starts with.
fn close_tag(text: &mut Text) -> Option<usize> {
    if !text.is(0, b'<') || !text.is(1, b'/') || !text.at(2).map(is_name_start).unwrap_or(false) {
        return None;
    }
    let mut i = text.skip(3, is_name_char);
    i = tag_end_space(text, i);
    if text.is(i, b'>') {
        return Some(i + 1);
    }
    None
}

/// What is left of a line once a tag is read must be nothing, or start as `start` says, for the line to start
/// an HTML block.
fn rest_is(rest: &[u8], any_space: bool) -> bool {
    match rest.first().copied() {
        None | Some(b'>') => true,
        Some(b'\n') => true,
        Some(b'\r') => any_space || rest == b"\r\n",
        Some(b' ') => true,
        Some(b'\t') | Some(0x0c) => any_space,
        Some(b'/') => rest.get(1).copied() == Some(b'>'),
        Some(_) => false,
    }
}

/// Whether nothing but spaces and a line ending is left.
fn only_spaces(rest: &[u8]) -> bool {
    let mut i = 0usize;
    while rest.get(i).copied() == Some(b' ') {
        i += 1;
    }
    let end = crate::util::tail(rest, i);
    end.is_empty() || end == b"\n" || end == b"\r\n"
}

/// What a line that is one whole tag has: whether the tag is a closing one, and whether it has attributes.
struct WholeTag {
    name_start: usize,
    name_end: usize,
    closing: bool,
    has_attributes: bool,
}

/// Reads `line` as one whole tag, open or closing, and nothing else: an HTML block of kind 7, unless its tag
/// is one of the block tags.
fn whole_tag(line: &[u8]) -> Option<WholeTag> {
    let mut text = Text::of_line(line);
    let mut i = 1usize;
    let mut closing = false;
    if text.is(i, b'/') {
        i = text.skip(i + 1, is_space_only);
        // The pattern's group is the slash with the spaces after it, and goldmark asks whether it is "/".
        closing = i == 2;
    }
    let name_start = i;
    if !text.at(i).map(is_name_start).unwrap_or(false) {
        return None;
    }
    i = text.skip(i, is_name_char);
    let name_end = i;
    let after = attributes(&mut text, i);
    let has_attributes = after != i;
    i = text.skip(after, is_space_only);
    if text.is(i, b'/') {
        i += 1;
    }
    if !text.is(i, b'>') {
        return None;
    }
    if !only_spaces(crate::util::tail(line, i + 1)) {
        return None;
    }
    Some(WholeTag { name_start, name_end, closing, has_attributes })
}

/// The kind of HTML block, 1 to 7, that `line` starts; 0 if it starts none. A block of kind 7 can't come right
/// after a paragraph's line.
pub fn block_start(line: Line, after_paragraph: bool) -> u8 {
    let mut spaces = 0usize;
    while line.at(spaces) == Some(b' ') {
        spaces += 1;
    }
    if spaces > 3 || line.at(spaces) != Some(b'<') {
        return 0;
    }
    let text = line.from(spaces).bytes;
    for tag in VERBATIM_TAGS {
        let name = tag.as_bytes();
        let named = starts_with_no_case(crate::util::tail(text, 1), name);
        if named && rest_is(crate::util::tail(text, 1 + name.len()), true) {
            return 1;
        }
    }
    if text.starts_with(b"<!--") {
        return 2;
    }
    if text.starts_with(b"<?") {
        return 3;
    }
    if text.starts_with(b"<!") && text.get(2).copied().map(|c| c.is_ascii_uppercase()).unwrap_or(false) {
        return 4;
    }
    if text.starts_with(b"<![CDATA[") {
        return 5;
    }
    if let Some(tag) = whole_tag(text) {
        let name = crate::util::sub(text, tag.name_start, tag.name_end);
        if in_tags(BLOCK_TAGS, name) {
            return 6;
        }
        let verbatim = name.eq_ignore_ascii_case(b"script")
            || name.eq_ignore_ascii_case(b"style")
            || name.eq_ignore_ascii_case(b"pre");
        if !verbatim && !after_paragraph && !(tag.closing && tag.has_attributes) {
            return 7;
        }
    }
    // Kind 6: a block tag's name, open or closing, and then a space, `>`, `/>` or the line's end.
    let mut i = 1usize;
    if text.get(i).copied() == Some(b'/') {
        i += 1;
        while text.get(i).copied() == Some(b' ') {
            i += 1;
        }
    }
    let name_start = i;
    while text.get(i).copied().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
        i += 1;
    }
    if i == name_start {
        return 0;
    }
    while text.get(i).copied().map(is_name_char).unwrap_or(false) {
        i += 1;
    }
    if in_tags(BLOCK_TAGS, crate::util::sub(text, name_start, i)) && rest_is(crate::util::tail(text, i), false) {
        return 6;
    }
    0
}

/// Whether `line` holds what ends an HTML block of `kind`, which is one of 1 to 5.
pub fn block_end(line: Line, kind: u8) -> bool {
    match kind {
        1 => {
            let text = line.bytes;
            let mut i = 0usize;
            while let Some(at) = crate::util::find(crate::util::tail(text, i), b"</") {
                let rest = crate::util::tail(text, i + at + 2);
                for tag in VERBATIM_TAGS {
                    let name = tag.as_bytes();
                    if starts_with_no_case(rest, name) && rest.get(name.len()).copied() == Some(b'>') {
                        return true;
                    }
                }
                i += at + 2;
            }
            false
        }
        2 => line.contains(b"-->"),
        3 => line.contains(b"?>"),
        4 => line.contains(b">"),
        5 => line.contains(b"]]>"),
        _ => false,
    }
}

/// Goes past what `closer` ends, which may be lines below. False, and nowhere, if the block has no `closer`.
fn until(block: &mut BlockReader, closer: &[u8], skip: usize) -> bool {
    let mark = block.mark();
    let mut offset = skip;
    loop {
        let line = match block.peek_line() {
            Some(line) => line,
            None => break,
        };
        if let Some(at) = crate::util::find(crate::util::tail(line.bytes, offset), closer) {
            block.advance(line.pad + offset + at + closer.len());
            return true;
        }
        offset = 0;
        block.advance_line();
    }
    block.reset(mark);
    false
}

/// Goes past the inline HTML at the reader's position, which is at a `<`. False if there is none.
pub fn inline(block: &mut BlockReader) -> bool {
    let line = match block.peek_line() {
        Some(line) => line,
        None => return false,
    };
    let text = line.bytes;
    if line.pad != 0 {
        return false;
    }
    let second = text.get(1).copied().unwrap_or(0);
    if second.is_ascii_alphanumeric() {
        let found = open_tag(&mut Text::of_block(block));
        return match found {
            Some(n) => {
                block.advance(n);
                true
            }
            None => false,
        };
    }
    if second == b'/' && text.get(2).copied().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false) {
        let found = close_tag(&mut Text::of_block(block));
        return match found {
            Some(n) => {
                block.advance(n);
                true
            }
            None => false,
        };
    }
    if text.starts_with(b"<!--") {
        if text.starts_with(b"<!-->") {
            block.advance(5);
            return true;
        }
        if text.starts_with(b"<!--->") {
            block.advance(6);
            return true;
        }
        return until(block, b"-->", 4);
    }
    if text.starts_with(b"<?") {
        return until(block, b"?>", 0);
    }
    if second == b'!' && text.get(2).copied().map(|c| c.is_ascii_uppercase()).unwrap_or(false) {
        return until(block, b">", 0);
    }
    if text.starts_with(b"<![CDATA[") {
        return until(block, b"]]>", 0);
    }
    false
}
