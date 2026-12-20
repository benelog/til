//! GFM tables, which are made from a paragraph when it closes.

use crate::block::Document;
use crate::block::Kind;
use crate::util::Line;
use crate::util::Seg;
use crate::util::indent_width;
use crate::util::is_blank;
use crate::util::is_space;

/// White space as a regular expression's `\s` has it, which leaves out the vertical tab.
fn is_regex_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == 0x0c || c == b'\r'
}

/// Whether `cell` of a delimiter row is dashes, with a colon at either end or none, and white space around.
fn is_delimiter_cell(cell: &[u8]) -> bool {
    let mut inner = cell;
    while inner.first().copied().map(is_regex_space).unwrap_or(false) {
        inner = crate::util::tail(inner, 1);
    }
    while inner.last().copied().map(is_regex_space).unwrap_or(false) {
        inner = crate::util::sub(inner, 0, inner.len() - 1);
    }
    if inner.first().copied() == Some(b':') {
        inner = crate::util::tail(inner, 1);
    }
    if inner.len() > 1 && inner.last().copied() == Some(b':') {
        inner = crate::util::sub(inner, 0, inner.len() - 1);
    }
    if inner.is_empty() {
        return false;
    }
    for &c in inner {
        if c != b'-' {
            return false;
        }
    }
    true
}

/// How many columns the delimiter row `line` has, if it is one.
fn delimiter_row(line: Line) -> Option<usize> {
    if indent_width(line, 0).0 > 3 {
        return None;
    }
    let mut bytes: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(c) = line.at(i) {
        bytes.push(c);
        i += 1;
    }
    let mut all_dashes = true;
    for &c in bytes.iter() {
        if c != b'-' {
            all_dashes = false;
        }
        if !(is_space(c) || c == b'-' || c == b'|' || c == b':') {
            return None;
        }
    }
    if all_dashes {
        return None;
    }
    let mut cells: Vec<&[u8]> = bytes.split(|&c| c == b'|').collect();
    if cells.first().map(|cell| is_blank(cell)).unwrap_or(false) {
        cells.remove(0);
    }
    if cells.last().map(|cell| is_blank(cell)).unwrap_or(false) {
        cells.pop();
    }
    if cells.is_empty() {
        return None;
    }
    for cell in cells.iter() {
        if !is_delimiter_cell(cell) {
            return None;
        }
    }
    Some(cells.len())
}

/// How many empty cells a document's tables get where rows are shorter than their header. goldmark has no limit,
/// so that a wide header and many short rows make a page that grows with the square of the source.
const MAX_PADDED_CELLS: usize = 65_536;

/// Makes a row of the line `seg`. A header row takes every cell that it has; another row takes `columns` cells,
/// and gets empty ones where it has fewer, while the document may have more of those.
fn row(doc: &mut Document, seg: Seg, columns: usize, header: bool) -> usize {
    let src = doc.src;
    let seg = seg.trim_left_space(src).trim_right_space(src);
    let line = seg.raw(src);
    let node = doc.add(if header { Kind::TableHeader } else { Kind::TableRow });
    let mut pos = 0usize;
    let mut limit = line.len();
    if line.first().copied() == Some(b'|') {
        pos += 1;
    }
    if line.last().copied() == Some(b'|') {
        limit -= 1;
    }
    let mut count = 0usize;
    while pos < limit {
        if count >= columns && !header {
            return node;
        }
        let mut has_backtick = false;
        let mut close = pos;
        while close < limit {
            let c = line.get(close).copied().unwrap_or(0);
            if c == b'`' {
                has_backtick = true;
            }
            if c == b'|' {
                if close == 0 || line.get(close - 1).copied() != Some(b'\\') {
                    break;
                }
                if has_backtick {
                    doc.escaped_pipes.push(seg.start + close - 1);
                }
            }
            close += 1;
        }
        let cell = doc.add(Kind::TableCell);
        let text = Seg::new(seg.start + pos, seg.start + close).trim_left_space(src).trim_right_space(src);
        if let Some(block) = doc.blocks.get_mut(cell) {
            block.lines.push(text);
        }
        doc.tree.append(node, cell);
        pos = close + 1;
        count += 1;
    }
    while count < columns && doc.padded_cells < MAX_PADDED_CELLS {
        let cell = doc.add(Kind::TableCell);
        doc.tree.append(node, cell);
        doc.padded_cells += 1;
        count += 1;
    }
    node
}

/// Makes a table of the paragraph `node` from the line before its first delimiter row on, if that line has as
/// many cells as the delimiter row. The lines before it stay a paragraph.
pub fn transform(doc: &mut Document, node: usize) {
    let lines: Vec<Seg> = doc.lines(node).to_vec();
    if lines.len() < 2 {
        return;
    }
    let mut i = 1usize;
    while let Some(seg) = lines.get(i) {
        let columns = match delimiter_row(seg.line(doc.src)) {
            Some(columns) => columns,
            None => {
                i += 1;
                continue;
            }
        };
        let above = match lines.get(i - 1) {
            Some(above) => *above,
            None => return,
        };
        let header = row(doc, above, columns, true);
        if doc.tree.count(header) != columns {
            return;
        }
        let table = doc.add(Kind::Table);
        doc.tree.append(table, header);
        let mut j = i + 1;
        while let Some(seg) = lines.get(j) {
            let body = row(doc, *seg, columns, false);
            doc.tree.append(table, body);
            j += 1;
        }
        let parent = doc.tree.parent(node);
        doc.tree.insert_after(parent, node, table);
        if i == 1 {
            doc.tree.remove(parent, node);
        }
        if let Some(block) = doc.blocks.get_mut(node) {
            block.lines.truncate(i - 1);
            if let Some(last) = block.lines.last_mut() {
                last.stop = last.stop.saturating_sub(1);
            }
        }
        return;
    }
}
