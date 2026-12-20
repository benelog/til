//! Link reference definitions, which are taken off the front of a paragraph when it closes.

use crate::block::Document;
use crate::block::Kind;
use crate::block::Reference;
use crate::reader::BlockReader;
use crate::util::Seg;
use crate::util::is_blank;

/// One definition: the lines that it takes, from `start` up to `end`.
struct Found {
    reference: Reference,
    start: usize,
    end: usize,
}

/// How deep the parentheses of a bare destination may nest. goldmark has no limit, and then takes time that
/// grows with the square of a line's length to find that `[a](b[a](b[a](b` holds no link.
const MAX_PARENTHESES: usize = 32;

/// Reads a link's destination, in angle brackets or bare. `None` if there is none. `unclosed` is where a line
/// ends in which a destination's `<` was found to have no `>`: later in that line there is none either.
pub fn destination(block: &mut BlockReader, unclosed: &mut usize) -> Option<Vec<u8>> {
    block.skip_spaces();
    let line = match block.peek_line() {
        Some(line) => line,
        None => return None,
    };
    if block.peek() == Some(b'<') {
        let stop = block.pos().stop;
        if *unclosed == stop {
            return None;
        }
        let mut i = 1usize;
        while let Some(c) = line.at(i) {
            if c == b'\\' && line.at(i + 1).map(crate::util::is_punct).unwrap_or(false) {
                i += 2;
                continue;
            }
            if c == b'>' {
                block.advance(i + 1);
                return Some(collect(line, 1, i));
            }
            i += 1;
        }
        *unclosed = stop;
        return None;
    }
    let mut opened = 0usize;
    let mut i = 0usize;
    while let Some(c) = line.at(i) {
        if c == b'\\' && line.at(i + 1).map(crate::util::is_punct).unwrap_or(false) {
            i += 2;
            continue;
        }
        if c == b'(' {
            opened += 1;
            if opened > MAX_PARENTHESES {
                return None;
            }
        } else if c == b')' {
            if opened == 0 {
                break;
            }
            opened -= 1;
        } else if crate::util::is_space(c) {
            break;
        }
        i += 1;
    }
    let i = if i > line.len() { line.len() } else { i };
    block.advance(i);
    if i == 0 {
        return None;
    }
    Some(collect(line, 0, i))
}

fn collect(line: crate::util::Line, from: usize, to: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = from;
    while i < to {
        match line.at(i) {
            Some(c) => out.push(c),
            None => break,
        }
        i += 1;
    }
    out
}

/// Reads a link's title, in quotes or parentheses. `None` if there is none.
pub fn title(block: &mut BlockReader) -> Option<Vec<u8>> {
    block.skip_spaces();
    let opener = match block.peek() {
        Some(c) if c == b'"' || c == b'\'' || c == b'(' => c,
        _ => return None,
    };
    let closer = if opener == b'(' { b')' } else { opener };
    block.advance(1);
    let segs = block.find_closure(opener, closer)?;
    Some(block.values(&segs))
}

/// The form of a label by which a reference finds its definition: trimmed, case folded, and with each run of
/// white space as one space.
pub fn normalize(label: &[u8]) -> Vec<u8> {
    // Here alone, a vertical tab and a form feed are trimmed too.
    let wide = |c: u8| crate::util::is_space(c) || c == 0x0b || c == 0x0c;
    let mut start = 0usize;
    while label.get(start).copied().map(wide).unwrap_or(false) {
        start += 1;
    }
    let mut stop = label.len();
    while stop > start && label.get(stop - 1).copied().map(wide).unwrap_or(false) {
        stop -= 1;
    }
    let folded = crate::unicode::fold(crate::util::sub(label, start, stop));
    let mut out: Vec<u8> = Vec::new();
    let mut in_space = false;
    for &c in folded.iter() {
        if crate::util::is_space(c) {
            in_space = true;
            continue;
        }
        if in_space {
            out.push(b' ');
            in_space = false;
        }
        out.push(c);
    }
    if in_space {
        out.push(b' ');
    }
    out
}

/// Reads one definition where the reader is.
fn definition(block: &mut BlockReader) -> Option<Found> {
    block.skip_spaces();
    let line = block.peek_line()?;
    let start = block.line_number();
    if line.at(0) != Some(b'[') {
        return None;
    }
    block.advance(1);
    let segs = block.find_closure(b'[', b']')?;
    let label = block.values(&segs);
    if is_blank(&label) {
        return None;
    }
    if block.peek() != Some(b':') {
        return None;
    }
    block.advance(1);
    block.skip_spaces();
    let mut unclosed = usize::MAX;
    let destination = destination(block, &mut unclosed)?;
    let at_end = match block.peek_line() {
        Some(line) => line.is_blank(),
        None => true,
    };
    let end = block.line_number();
    let spaces = block.skip_spaces();
    let key = normalize(&label);
    let opener = match block.peek() {
        Some(c) if c == b'"' || c == b'\'' || c == b'(' => c,
        _ => {
            if !at_end {
                return None;
            }
            let reference = Reference { key, destination, title: None, order: 0 };
            return Some(Found { reference, start, end: end + 1 });
        }
    };
    if spaces == 0 {
        return None;
    }
    block.advance(1);
    let closer = if opener == b'(' { b')' } else { opener };
    let segs = match block.find_closure(opener, closer) {
        Some(segs) => segs,
        None => {
            if !at_end {
                return None;
            }
            block.advance_line();
            let reference = Reference { key, destination, title: None, order: 0 };
            return Some(Found { reference, start, end: end + 1 });
        }
    };
    let title = block.values(&segs);
    let junk = match block.peek_line() {
        Some(line) => !line.is_blank(),
        None => false,
    };
    if junk {
        if !at_end {
            return None;
        }
        return Some(Found { reference: Reference { key, destination, title: Some(title), order: 0 }, start, end });
    }
    let end = block.line_number();
    Some(Found { reference: Reference { key, destination, title: Some(title), order: 0 }, start, end: end + 1 })
}

/// Takes the definitions off the front of the paragraph `node`, and the paragraph out of the tree if nothing is
/// left of it.
pub fn transform(doc: &mut Document, node: usize) {
    let lines: Vec<Seg> = doc.lines(node).to_vec();
    // Nearly every paragraph starts with something else, and need not be read here.
    let starts = match lines.first() {
        Some(seg) => {
            let raw = seg.raw(doc.src);
            raw.get(crate::util::left_space_len(raw)).copied() == Some(b'[')
        }
        None => false,
    };
    if !starts {
        return;
    }
    let mut removes: Vec<(usize, usize)> = Vec::new();
    let parent = doc.tree.parent(node);
    let blank = doc.blocks.get(node).map(|block| block.blank_before).unwrap_or(false);
    {
        let mut block = BlockReader::new(doc.src, &lines);
        loop {
            let found = match definition(&mut block) {
                Some(found) => found,
                None => break,
            };
            let reference = doc.add(Kind::LinkRef);
            if found.start == 0 {
                if let Some(b) = doc.blocks.get_mut(reference) {
                    b.blank_before = blank;
                }
            }
            doc.tree.insert_before(parent, node, reference);
            doc.references.push(found.reference);
            let end = if found.start == found.end { found.end + 1 } else { found.end };
            removes.push((found.start, end));
        }
    }
    if removes.is_empty() {
        return;
    }
    // goldmark cuts each definition's lines out of what is left, counting from where the one before ended. The
    // definitions nearly always follow each other from the first line, and then that only moves the front.
    let mut left = lines;
    let mut front = 0usize;
    let mut offset = 0usize;
    for &(start, end) in removes.iter() {
        if front >= left.len() {
            break;
        }
        let from = end.saturating_sub(offset);
        let keep = start.saturating_sub(offset);
        if keep == 0 {
            front += from;
        } else if front + keep < left.len() {
            let stop = if front + from < left.len() { front + from } else { left.len() };
            if front + keep < stop {
                left.drain(front + keep..stop);
            }
        }
        offset = end;
    }
    let left: Vec<Seg> = match left.get(front..) {
        Some(rest) => rest.to_vec(),
        None => Vec::new(),
    };
    if left.is_empty() {
        doc.tree.remove(parent, node);
        return;
    }
    if let Some(b) = doc.blocks.get_mut(node) {
        b.lines = left;
    }
}
