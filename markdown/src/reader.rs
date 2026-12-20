//! Readers that go through the source a line at a time: one over all of it, for blocks, and one over the lines of
//! a single block, for inlines.

use crate::util::Line;
use crate::util::Seg;
use crate::util::is_punct;
use crate::util::is_space;
use crate::util::rune_at;
use crate::util::tab_width;

/// The width in columns of `src` from `head` up to `pos`.
fn columns(src: &[u8], head: usize, pos: usize) -> usize {
    let mut v = 0usize;
    let mut i = head;
    while i < pos {
        match src.get(i) {
            Some(b'\t') => v += tab_width(v),
            Some(_) => v += 1,
            None => break,
        }
        i += 1;
    }
    v
}

/// Reads the whole source.
pub struct Reader<'a> {
    pub src: &'a [u8],
    /// What is left of the current line.
    pub pos: Seg,
    head: usize,
}

impl<'a> Reader<'a> {
    pub fn new(src: &'a [u8]) -> Reader<'a> {
        let mut reader = Reader { src, pos: Seg::new(0, 0), head: 0 };
        reader.advance_line();
        reader
    }

    /// What is left of the current line, or `None` at the end of the source.
    pub fn peek_line(&self) -> Option<Line<'a>> {
        if self.pos.start < self.src.len() {
            return Some(self.pos.line(self.src));
        }
        None
    }

    /// The column at which the rest of the line starts.
    pub fn line_offset(&self) -> usize {
        columns(self.src, self.head, self.pos.start).saturating_sub(self.pos.pad)
    }

    /// The column of the byte before the reader's position.
    pub fn offset_before(&self) -> usize {
        columns(self.src, self.head, self.pos.start.saturating_sub(1))
    }

    /// Steps one byte back, as goldmark does where a list item's line isn't indented as far as the item.
    pub fn step_back(&mut self) {
        if self.pos.pad == 0 && self.pos.start > 0 {
            self.pos.start -= 1;
        }
    }

    pub fn advance(&mut self, n: usize) {
        let mut left = n;
        while left > 0 && self.pos.start < self.src.len() {
            left -= 1;
            if self.pos.pad != 0 {
                self.pos.pad -= 1;
                continue;
            }
            if self.src.get(self.pos.start).copied() == Some(b'\n') {
                self.advance_line();
                continue;
            }
            self.pos.start += 1;
        }
    }

    pub fn advance_and_set_padding(&mut self, n: usize, padding: usize) {
        self.advance(n);
        if padding > self.pos.pad {
            self.pos.pad = padding;
        }
    }

    /// Goes to the line's line feed, or to the end of the source if it has none.
    pub fn advance_to_eol(&mut self) {
        if self.pos.start >= self.src.len() {
            return;
        }
        let rest = crate::util::sub(self.src, self.pos.start, self.pos.stop);
        match crate::util::find_byte(rest, b'\n') {
            Some(i) => self.pos.start += i,
            None => self.pos.start = self.src.len(),
        }
        self.pos.pad = 0;
    }

    pub fn advance_line(&mut self) {
        self.pos.start = self.pos.stop;
        self.head = self.pos.start;
        if self.pos.start >= self.src.len() {
            return;
        }
        self.pos.stop = self.src.len();
        let rest = crate::util::tail(self.src, self.pos.start);
        if let Some(i) = crate::util::find_byte(rest, b'\n') {
            self.pos.stop = self.pos.start + i + 1;
        }
        self.pos.pad = 0;
    }

    /// Skips lines of white space. False at the end of the source.
    pub fn skip_blank_lines(&mut self) -> bool {
        loop {
            match self.peek_line() {
                None => return false,
                Some(line) => {
                    if !line.is_blank() {
                        return true;
                    }
                    self.advance_line();
                }
            }
        }
    }
}

/// Where a `BlockReader` is: the line, and what is left of it.
#[derive(Clone, Copy)]
pub struct Mark {
    pub line: usize,
    pub pos: Seg,
}

/// Reads the lines of one block.
#[derive(Clone, Copy)]
pub struct BlockReader<'a> {
    pub src: &'a [u8],
    segs: &'a [Seg],
    line: usize,
    pos: Seg,
    head: usize,
    last: usize,
}

impl<'a> BlockReader<'a> {
    pub fn new(src: &'a [u8], segs: &'a [Seg]) -> BlockReader<'a> {
        let last = match segs.last() {
            Some(seg) => seg.stop,
            None => 0,
        };
        let pos = match segs.first() {
            Some(seg) => *seg,
            None => Seg::new(0, 0),
        };
        BlockReader { src, segs, line: 0, pos, head: pos.start, last }
    }

    fn live(&self) -> bool {
        self.line < self.segs.len() && self.pos.start < self.last
    }

    pub fn peek(&self) -> Option<u8> {
        if !self.live() {
            return None;
        }
        if self.pos.pad != 0 {
            return Some(b' ');
        }
        self.src.get(self.pos.start).copied()
    }

    pub fn peek_line(&self) -> Option<Line<'a>> {
        if self.live() {
            return Some(self.pos.line(self.src));
        }
        None
    }

    pub fn mark(&self) -> Mark {
        Mark { line: self.line, pos: self.pos }
    }

    pub fn reset(&mut self, mark: Mark) {
        self.line = mark.line;
        self.pos = mark.pos;
        if let Some(seg) = self.segs.get(mark.line) {
            self.head = seg.start;
        }
    }

    pub fn advance_line(&mut self) {
        self.line += 1;
        if let Some(seg) = self.segs.get(self.line) {
            self.head = seg.start;
            self.pos = *seg;
        }
        self.head = self.pos.start;
    }

    pub fn advance(&mut self, n: usize) {
        if n < self.pos.stop.saturating_sub(self.pos.start) && self.pos.pad == 0 {
            self.pos.start += n;
            return;
        }
        let mut left = n;
        while left > 0 {
            left -= 1;
            if self.pos.pad != 0 {
                self.pos.pad -= 1;
                continue;
            }
            if self.pos.start + 1 >= self.pos.stop && self.pos.stop < self.last {
                if self.line >= self.segs.len() {
                    return;
                }
                self.advance_line();
                continue;
            }
            if self.pos.start > self.last {
                return;
            }
            self.pos.start += 1;
        }
    }

    /// The character before the reader's position, as far as emphasis cares: a line feed at the start.
    pub fn preceding(&self) -> u32 {
        if self.pos.pad != 0 {
            return b' ' as u32;
        }
        let first = match self.segs.first() {
            Some(seg) => seg.start,
            None => return b'\n' as u32,
        };
        if (self.line == 0 && self.pos.start <= first) || self.pos.start == 0 || self.pos.start > self.src.len() {
            return b'\n' as u32;
        }
        rune_at(self.src, self.pos.start - 1)
    }

    /// Skips white space, across lines. Returns how many bytes it skipped.
    pub fn skip_spaces(&mut self) -> usize {
        let mut count = 0usize;
        loop {
            match self.peek() {
                Some(c) if is_space(c) => {
                    count += 1;
                    self.advance(1);
                }
                _ => return count,
            }
        }
    }

    /// Reads up to the `closer` that isn't escaped, across lines, and goes past it. Gives the segments read, or
    /// `None` if the block ends first or an `opener` that differs from the closer comes first.
    pub fn find_closure(&mut self, opener: u8, closer: u8) -> Option<Vec<Seg>> {
        let mut found: Vec<Seg> = Vec::new();
        loop {
            let line = match self.peek_line() {
                Some(line) => line,
                None => return None,
            };
            let seg = self.pos;
            let mut i = 0usize;
            while let Some(c) = line.at(i) {
                if c == b'\\' {
                    if let Some(next) = line.at(i + 1) {
                        if is_punct(next) {
                            i += 2;
                            continue;
                        }
                    }
                }
                if c == closer {
                    found.push(seg.with_stop((seg.start + i).saturating_sub(seg.pad)));
                    self.advance(i + 1);
                    return Some(found);
                }
                if c == opener {
                    return None;
                }
                i += 1;
            }
            self.advance_line();
            found.push(seg);
        }
    }

    /// The bytes that `seg` covers, which may span lines of the block.
    pub fn value(&self, seg: Seg) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        // The last line that starts at or before the segment, or the first line.
        let mut lo = 0usize;
        let mut hi = self.segs.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.segs.get(mid) {
                Some(s) if s.start <= seg.start => lo = mid + 1,
                _ => hi = mid,
            }
        }
        let mut line = lo.saturating_sub(1);
        let mut from = seg.start;
        while let Some(s) = self.segs.get(line) {
            let mut i = 0usize;
            while i < s.pad {
                out.push(b' ');
                i += 1;
            }
            let stop = if seg.stop < s.stop { seg.stop } else { s.stop };
            out.extend_from_slice(crate::util::sub(self.src, from, stop));
            if s.stop > seg.stop {
                break;
            }
            line += 1;
            from = match self.segs.get(line) {
                Some(next) => next.start,
                None => break,
            };
        }
        out
    }

    /// The bytes of several segments, each read with `value`.
    pub fn values(&self, segs: &[Seg]) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        for seg in segs {
            out.extend_from_slice(&self.value(*seg));
        }
        out
    }

    pub fn line_number(&self) -> usize {
        self.line
    }

    pub fn pos(&self) -> Seg {
        self.pos
    }
}
