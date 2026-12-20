//! The second pass: the text of a block becomes a tree of inlines.

use crate::block::Reference;
use crate::reader::BlockReader;
use crate::reader::Mark;
use crate::tree::Forest;
use crate::util::Line;
use crate::util::NONE;
use crate::util::Seg;
use crate::util::is_punct;
use crate::util::is_space;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// What holds the inlines of one block.
    Root,
    Text,
    CodeSpan,
    Emphasis,
    Strikethrough,
    Link,
    Image,
    AutoLink,
    RawHtml,
    Checkbox,
    /// A run of `*`, `_` or `~` that may yet open or close emphasis.
    Delimiter,
    /// A `[` or `![` that may yet turn out to open a link.
    Label,
}

#[derive(Clone, Copy)]
pub struct Node {
    pub kind: Kind,
    pub seg: Seg,
    /// A text that ends its line.
    pub soft: bool,
    /// A text that ends in a hard line break.
    pub hard: bool,
    /// The level of emphasis, 1 or 2.
    pub level: u8,
    /// A checked checkbox, a label of an image, or an autolink of an email address.
    pub flag: bool,
    /// An autolink that starts with `www.`, whose URL gets `http://` in front.
    pub www: bool,
    /// Where a link's or an image's target is in `Inlines::targets`.
    pub target: usize,
    pub can_open: bool,
    pub can_close: bool,
    /// How many characters of a delimiter are left, and how many it had.
    pub length: usize,
    pub original: usize,
    pub char: u8,
    prev_delimiter: usize,
    next_delimiter: usize,
    /// The last delimiter before a label.
    bottom: usize,
}

/// Where a link or an image goes.
pub struct Target {
    pub destination: Vec<u8>,
    pub title: Option<Vec<u8>>,
}

pub struct Inlines {
    pub tree: Forest,
    pub nodes: Vec<Node>,
    pub targets: Vec<Target>,
    /// How many bytes of reference definitions the links of the document took so far.
    pub expanded: usize,
}

/// What the definitions that a document's reference links take may add up to, unless the document is longer.
/// goldmark has no limit, so that a long definition and many uses of it make a page that grows with the square
/// of the source. cmark has this one.
const MAX_EXPANSION: usize = 100_000;

impl Inlines {
    pub fn new() -> Inlines {
        Inlines { tree: Forest::new(), nodes: Vec::new(), targets: Vec::new(), expanded: 0 }
    }

    pub fn add(&mut self, kind: Kind, seg: Seg) -> usize {
        self.nodes.push(Node {
            kind,
            seg,
            soft: false,
            hard: false,
            level: 0,
            flag: false,
            www: false,
            target: NONE,
            can_open: false,
            can_close: false,
            length: 0,
            original: 0,
            char: 0,
            prev_delimiter: NONE,
            next_delimiter: NONE,
            bottom: NONE,
        });
        self.tree.add()
    }

    pub fn kind(&self, n: usize) -> Kind {
        match self.nodes.get(n) {
            Some(node) => node.kind,
            None => Kind::Root,
        }
    }

    fn is(&self, n: usize, kind: Kind) -> bool {
        match self.nodes.get(n) {
            Some(node) => node.kind == kind,
            None => false,
        }
    }

    fn seg(&self, n: usize) -> Seg {
        match self.nodes.get(n) {
            Some(node) => node.seg,
            None => Seg::new(0, 0),
        }
    }

    /// Whether `n` is a text that `seg` can be joined to.
    fn joins(&self, n: usize, seg: Seg) -> bool {
        match self.nodes.get(n) {
            Some(node) => node.kind == Kind::Text && node.seg.stop == seg.start && !node.soft,
            None => false,
        }
    }

    fn extend(&mut self, n: usize, stop: usize) {
        if let Some(node) = self.nodes.get_mut(n) {
            node.seg.stop = stop;
        }
    }

    /// Adds `seg` to the text that `parent` ends with, or as a new text.
    fn merge_or_append(&mut self, parent: usize, seg: Seg) {
        let last = self.tree.last(parent);
        if self.joins(last, seg) {
            self.extend(last, seg.stop);
        } else {
            let text = self.add(Kind::Text, seg);
            self.tree.append(parent, text);
        }
    }

    /// Turns the node `n` into the text `seg`, joined to the text before it if there is one.
    fn merge_or_replace(&mut self, n: usize, seg: Seg) {
        let parent = self.tree.parent(n);
        let prev = self.tree.prev(n);
        if self.joins(prev, seg) {
            self.extend(prev, seg.stop);
            self.tree.remove(parent, n);
        } else {
            let text = self.add(Kind::Text, seg);
            self.tree.replace(parent, n, text);
        }
    }
}

/// What parsing one block needs to keep.
struct State<'a> {
    src: &'a [u8],
    references: &'a [Reference],
    root: usize,
    first_delimiter: usize,
    last_delimiter: usize,
    /// The labels that are open, innermost last.
    labels: Vec<usize>,
    /// The link made last, which no label before it may wrap.
    last_link: usize,
    /// Whether the block is the first of a list item, where a checkbox may start it.
    checkbox: bool,
    /// For each length of a run of backticks, where the block's last such run starts, plus one. Built when the
    /// block's first code span is looked for.
    backticks: Option<Vec<usize>>,
    /// Where a run of an email address's characters ends that no address was found in.
    no_email_before: usize,
    /// Where the line ends in which a destination's `<` has no `>`.
    unclosed_angle: usize,
    /// `Inlines::expanded`, while a block is read.
    expanded: usize,
    /// The closers of raw HTML that the rest of the block doesn't have.
    no_comment_end: bool,
    no_instruction_end: bool,
    no_declaration_end: bool,
    no_cdata_end: bool,
    /// For each kind of closer, the delimiter up to which no opener fits it.
    floors: [usize; 18],
}

/// Parses the lines of one block, and gives the root of its inlines.
pub fn parse(inlines: &mut Inlines, src: &[u8], references: &[Reference], lines: &[Seg], checkbox: bool) -> usize {
    let root = inlines.add(Kind::Root, Seg::new(0, 0));
    let mut state = State {
        src,
        references,
        root,
        first_delimiter: NONE,
        last_delimiter: NONE,
        labels: Vec::new(),
        last_link: 0,
        checkbox,
        backticks: None,
        no_email_before: 0,
        unclosed_angle: NONE,
        expanded: inlines.expanded,
        no_comment_end: false,
        no_instruction_end: false,
        no_declaration_end: false,
        no_cdata_end: false,
        floors: [0; 18],
    };
    let mut block = BlockReader::new(src, lines);
    state.run(inlines, &mut block, lines);
    state.process_delimiters(inlines, NONE, false);
    state.close_labels(inlines);
    inlines.expanded = state.expanded;
    root
}

/// How a line ends: how many of its bytes are text, and what kind of break follows.
struct LineEnd {
    length: usize,
    soft: bool,
    hard: bool,
    /// A hard break that a backslash makes, where the spaces before it stay.
    visible: bool,
}

fn line_end(line: Line) -> LineEnd {
    let n = line.len();
    let at = |back: usize| -> Option<u8> { if back <= n { line.at(n - back) } else { None } };
    let newline = at(1) == Some(b'\n');
    if !newline {
        return LineEnd { length: n, soft: false, hard: false, visible: false };
    }
    if (n >= 3 && at(2) == Some(b'\\') && at(3) != Some(b'\\')) || (n == 2 && at(2) == Some(b'\\')) {
        return LineEnd { length: n - 2, soft: false, hard: true, visible: true };
    }
    if at(3) == Some(b'\\') && at(2) == Some(b'\r') && ((n >= 4 && at(4) != Some(b'\\')) || n == 3) {
        return LineEnd { length: n - 3, soft: false, hard: true, visible: true };
    }
    if n >= 3 && at(3) == Some(b' ') && at(2) == Some(b' ') {
        return LineEnd { length: n - 3, soft: false, hard: true, visible: false };
    }
    if n >= 4 && at(4) == Some(b' ') && at(3) == Some(b' ') && at(2) == Some(b'\r') {
        return LineEnd { length: n - 4, soft: false, hard: true, visible: false };
    }
    LineEnd { length: n, soft: true, hard: false, visible: false }
}

fn has_parsers(trigger: u8) -> bool {
    match trigger {
        b'`' | b'!' | b'[' | b']' | b'<' | b'*' | b'_' | b'~' | b' ' | b'(' => true,
        _ => false,
    }
}

impl<'a> State<'a> {
    fn run(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>, lines: &[Seg]) {
        let mut escaped = false;
        loop {
            let line = match block.peek_line() {
                Some(line) => line,
                None => break,
            };
            let end = line_end(line);
            let start_line = block.line_number();
            let mut start = block.pos();
            let mut pending = 0usize;
            let mut i = 0usize;
            let mut found = false;
            while i < end.length {
                let c = match line.at(i) {
                    Some(c) if c != b'\n' => c,
                    _ => break,
                };
                let space = is_space(c) && c != b'\r';
                let punct = is_punct(c);
                if (punct && !escaped) || space || i == 0 {
                    let trigger = if space || (i == 0 && !punct) { b' ' } else { c };
                    if has_parsers(trigger) {
                        block.advance(pending);
                        pending = 0;
                        let saved = block.mark();
                        if i != 0 {
                            inlines.merge_or_append(self.root, start.between(block.pos()));
                            start = block.pos();
                        }
                        let node = self.dispatch(inlines, block, trigger, saved, lines);
                        if node != NONE {
                            inlines.tree.append(self.root, node);
                            found = true;
                            break;
                        }
                    }
                }
                if !escaped && c == b'\\' {
                    escaped = true;
                } else {
                    escaped = false;
                }
                pending += 1;
                i += 1;
            }
            if found {
                continue;
            }
            block.advance(pending);
            if block.line_number() != start_line {
                continue;
            }
            let rest = start.between(block.pos());
            let seg = if end.hard && end.visible { rest } else { rest.trim_right_space(self.src) };
            let text = inlines.add(Kind::Text, seg);
            if let Some(node) = inlines.nodes.get_mut(text) {
                node.soft = end.soft;
                node.hard = end.hard;
            }
            inlines.tree.append(self.root, text);
            block.advance_line();
        }
    }

    /// Tries the parsers that `trigger` starts, in their order. The reader is back at `saved` if none takes it.
    fn dispatch(
        &mut self,
        inlines: &mut Inlines,
        block: &mut BlockReader<'a>,
        trigger: u8,
        saved: Mark,
        lines: &[Seg],
    ) -> usize {
        let mut step = 0usize;
        loop {
            let node = match (trigger, step) {
                (b'`', 0) => self.code_span(inlines, block, lines),
                (b'!', 0) | (b']', 0) | (b'[', 1) => self.link(inlines, block),
                (b'[', 0) => self.checkbox(inlines, block),
                (b'<', 0) => crate::autolink::angle(inlines, block),
                (b'<', 1) => self.raw_html(inlines, block),
                (b'*', 0) | (b'_', 0) => self.emphasis(inlines, block),
                (b'~', 0) => self.strikethrough(inlines, block),
                (b'*', 1) | (b'_', 1) | (b'~', 1) | (b' ', 0) | (b'(', 0) => self.linkify(inlines, block),
                _ => return NONE,
            };
            if node != NONE {
                return node;
            }
            block.reset(saved);
            step += 1;
        }
    }

    fn checkbox(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>) -> usize {
        if !self.checkbox || inlines.tree.first(self.root) != NONE {
            return NONE;
        }
        let line = match block.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let mark = match line.at(1) {
            Some(c) if c == b'x' || c == b'X' || c == b' ' || c == b'\t' || c == b'\n' || c == 0x0c || c == b'\r' => c,
            _ => return NONE,
        };
        if line.at(2) != Some(b']') {
            return NONE;
        }
        let mut n = 3usize;
        while let Some(c) = line.at(n) {
            if !(c == b' ' || c == b'\t' || c == b'\n' || c == 0x0c || c == b'\r') {
                break;
            }
            n += 1;
        }
        block.advance(n);
        let node = inlines.add(Kind::Checkbox, Seg::new(0, 0));
        if let Some(checkbox) = inlines.nodes.get_mut(node) {
            checkbox.flag = mark == b'x' || mark == b'X';
        }
        node
    }

    /// Finds, for each length of a run of backticks in the block, where the last one starts.
    fn backtick_runs(&self, lines: &[Seg]) -> Vec<usize> {
        let mut last: Vec<usize> = Vec::new();
        for seg in lines {
            let bytes = seg.raw(self.src);
            let mut i = 0usize;
            while i < bytes.len() {
                if bytes.get(i).copied() != Some(b'`') {
                    i += 1;
                    continue;
                }
                let from = i;
                while bytes.get(i).copied() == Some(b'`') {
                    i += 1;
                }
                let length = i - from;
                if last.len() <= length {
                    last.resize(length + 1, 0);
                }
                if let Some(slot) = last.get_mut(length) {
                    *slot = seg.start + from + 1;
                }
            }
        }
        last
    }

    fn code_span(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>, lines: &[Seg]) -> usize {
        let line = match block.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let opening = block.pos();
        let mut opener = 0usize;
        while line.at(opener) == Some(b'`') {
            opener += 1;
        }
        block.advance(opener);
        if self.backticks.is_none() {
            self.backticks = Some(self.backtick_runs(lines));
        }
        let last_run = match &self.backticks {
            Some(runs) => runs.get(opener).copied().unwrap_or(0),
            None => 0,
        };
        if last_run <= opening.start + 1 {
            // No run of this length comes later, so the backticks are text.
            return inlines.add(Kind::Text, opening.with_stop(opening.start + opener));
        }
        let after = block.mark();
        let node = inlines.add(Kind::CodeSpan, Seg::new(0, 0));
        loop {
            let line = match block.peek_line() {
                Some(line) => line,
                None => {
                    block.reset(after);
                    return inlines.add(Kind::Text, opening.with_stop(opening.start + opener));
                }
            };
            let seg = block.pos();
            let mut i = 0usize;
            let mut closed = false;
            while i < line.len() {
                if line.at(i) != Some(b'`') {
                    i += 1;
                    continue;
                }
                let from = i;
                while line.at(i) == Some(b'`') {
                    i += 1;
                }
                if i - from == opener {
                    let part = seg.with_stop((seg.start + from).saturating_sub(seg.pad));
                    if !part.is_empty() {
                        let text = inlines.add(Kind::Text, part);
                        inlines.tree.append(node, text);
                    }
                    block.advance(i);
                    closed = true;
                    break;
                }
            }
            if closed {
                break;
            }
            let text = inlines.add(Kind::Text, seg);
            inlines.tree.append(node, text);
            block.advance_line();
        }
        self.trim_code_span(inlines, node);
        node
    }

    /// Takes one space off each end of a code span that has one at both, unless it is all spaces.
    fn trim_code_span(&self, inlines: &mut Inlines, node: usize) {
        let first = inlines.tree.first(node);
        let last = inlines.tree.last(node);
        if first == NONE {
            return;
        }
        let mut blank = true;
        let mut child = first;
        while child != NONE {
            if !inlines.seg(child).line(self.src).is_blank() {
                blank = false;
                break;
            }
            child = inlines.tree.next(child);
        }
        if blank {
            return;
        }
        let head = inlines.seg(first);
        let tail = inlines.seg(last);
        let at_head = if head.is_empty() { None } else { self.src.get(head.start).copied() };
        let at_tail = if tail.is_empty() || tail.stop == 0 { None } else { self.src.get(tail.stop - 1).copied() };
        let spaced = |c: Option<u8>| c == Some(b' ') || c == Some(b'\n');
        if spaced(at_head) && spaced(at_tail) {
            if let Some(n) = inlines.nodes.get_mut(first) {
                n.seg.start += 1;
            }
            if let Some(n) = inlines.nodes.get_mut(last) {
                n.seg.stop = n.seg.stop.saturating_sub(1);
            }
        }
    }

    fn raw_html(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>) -> usize {
        let line = match block.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let text = line.bytes;
        let third = text.get(2).copied().unwrap_or(0);
        // What the rest of the block was found not to close is not looked for again.
        if text.starts_with(b"<!--") {
            if self.no_comment_end && !text.starts_with(b"<!-->") && !text.starts_with(b"<!--->") {
                return NONE;
            }
        } else if text.starts_with(b"<?") {
            if self.no_instruction_end {
                return NONE;
            }
        } else if text.starts_with(b"<!") && third.is_ascii_uppercase() {
            if self.no_declaration_end {
                return NONE;
            }
        } else if text.starts_with(b"<![CDATA[") && self.no_cdata_end {
            return NONE;
        }
        if crate::html::inline(block) {
            return inlines.add(Kind::RawHtml, Seg::new(0, 0));
        }
        if text.starts_with(b"<!--") {
            self.no_comment_end = true;
        } else if text.starts_with(b"<?") {
            self.no_instruction_end = true;
        } else if text.starts_with(b"<!") && third.is_ascii_uppercase() {
            self.no_declaration_end = true;
        } else if text.starts_with(b"<![CDATA[") {
            self.no_cdata_end = true;
        }
        NONE
    }

    fn push_delimiter(&mut self, inlines: &mut Inlines, node: usize) {
        if self.first_delimiter == NONE {
            self.first_delimiter = node;
            self.last_delimiter = node;
            return;
        }
        let last = self.last_delimiter;
        self.last_delimiter = node;
        if let Some(n) = inlines.nodes.get_mut(last) {
            n.next_delimiter = node;
        }
        if let Some(n) = inlines.nodes.get_mut(node) {
            n.prev_delimiter = last;
        }
    }

    /// Reads a run of `char` as a delimiter, and decides from the characters around it whether it can open or
    /// close.
    fn scan_delimiter(&self, inlines: &mut Inlines, block: &BlockReader<'a>, line: Line) -> usize {
        let char = line.at(0).unwrap_or(0);
        let mut length = 0usize;
        while line.at(length) == Some(char) {
            length += 1;
        }
        let before = block.preceding();
        let after = if length >= line.len() {
            b' ' as u32
        } else {
            crate::util::decode(line.bytes, length - line.pad.min(length)).0
        };
        let before_punct = crate::unicode::is_punct(before);
        let before_space = crate::unicode::is_space(before);
        let after_punct = crate::unicode::is_punct(after);
        let after_space = crate::unicode::is_space(after);
        let left = !after_space && (!after_punct || before_space || before_punct);
        let right = !before_space && (!before_punct || after_space || after_punct);
        let pos = block.pos();
        let node = inlines.add(Kind::Delimiter, pos.with_stop(pos.start + length));
        if let Some(n) = inlines.nodes.get_mut(node) {
            if char == b'_' {
                n.can_open = left && (!right || before_punct);
                n.can_close = right && (!left || after_punct);
            } else {
                n.can_open = left;
                n.can_close = right;
            }
            n.length = length;
            n.original = length;
            n.char = char;
        }
        node
    }

    fn emphasis(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>) -> usize {
        let line = match block.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let node = self.scan_delimiter(inlines, block, line);
        let length = inlines.nodes.get(node).map(|n| n.original).unwrap_or(1);
        block.advance(length);
        self.push_delimiter(inlines, node);
        node
    }

    fn strikethrough(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>) -> usize {
        let line = match block.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let long = line.at(1) == Some(b'~') && line.at(2) == Some(b'~');
        if long || block.preceding() == b'~' as u32 {
            return NONE;
        }
        let node = self.scan_delimiter(inlines, block, line);
        let length = inlines.nodes.get(node).map(|n| n.original).unwrap_or(1);
        block.advance(length);
        self.push_delimiter(inlines, node);
        node
    }

    /// Takes the delimiter `d` off the list, and makes text of what is left of it.
    fn remove_delimiter(&mut self, inlines: &mut Inlines, d: usize) {
        let (prev, next, length, seg) = match inlines.nodes.get(d) {
            Some(n) => (n.prev_delimiter, n.next_delimiter, n.length, n.seg),
            None => return,
        };
        if prev == NONE {
            self.first_delimiter = next;
        } else if let Some(n) = inlines.nodes.get_mut(prev) {
            n.next_delimiter = next;
        }
        if next == NONE {
            self.last_delimiter = prev;
        } else if let Some(n) = inlines.nodes.get_mut(next) {
            n.prev_delimiter = prev;
        }
        if let Some(n) = inlines.nodes.get_mut(d) {
            n.next_delimiter = NONE;
            n.prev_delimiter = NONE;
        }
        if length != 0 {
            inlines.merge_or_replace(d, seg);
        } else {
            inlines.tree.detach(d);
        }
    }

    /// Makes text of every delimiter after `bottom`.
    fn clear_delimiters(&mut self, inlines: &mut Inlines, bottom: usize) {
        let mut d = self.last_delimiter;
        while d != NONE && d != bottom {
            let prev = inlines.nodes.get(d).map(|n| n.prev_delimiter).unwrap_or(NONE);
            self.remove_delimiter(inlines, d);
            d = prev;
        }
    }

    /// Which of `floors` holds for the closer `d`.
    fn floor_slot(&self, inlines: &Inlines, d: usize) -> usize {
        let (char, can_open, original) = match inlines.nodes.get(d) {
            Some(n) => (n.char, n.can_open, n.original),
            None => return 0,
        };
        let by_char = match char {
            b'*' => 0usize,
            b'_' => 1usize,
            _ => 2usize,
        };
        by_char * 6 + (if can_open { 3 } else { 0 }) + original % 3
    }

    /// How many characters the opener and the closer give to emphasis between them; 0 if they don't fit.
    fn consumption(&self, inlines: &Inlines, opener: usize, closer: usize) -> usize {
        let (o, c) = match (inlines.nodes.get(opener), inlines.nodes.get(closer)) {
            (Some(o), Some(c)) => (o, c),
            _ => return 0,
        };
        if (o.can_close || c.can_open) && (o.original + c.original) % 3 == 0 && c.original % 3 != 0 {
            return 0;
        }
        if o.length >= 2 && c.length >= 2 { 2 } else { 1 }
    }

    /// The opener that the closer fits, and how many characters they give.
    fn find_opener(&mut self, inlines: &Inlines, closer: usize, bottom: usize) -> (usize, usize) {
        let slot = self.floor_slot(inlines, closer);
        let floor = self.floors.get(slot).copied().unwrap_or(0);
        let char = inlines.nodes.get(closer).map(|n| n.char).unwrap_or(0);
        let mut opener = inlines.nodes.get(closer).map(|n| n.prev_delimiter).unwrap_or(NONE);
        while opener != NONE && opener != bottom && opener >= floor {
            let (can_open, opener_char, prev) = match inlines.nodes.get(opener) {
                Some(n) => (n.can_open, n.char, n.prev_delimiter),
                None => break,
            };
            if can_open && opener_char == char {
                let consume = self.consumption(inlines, opener, closer);
                if consume > 0 {
                    return (opener, consume);
                }
            }
            opener = prev;
        }
        // No delimiter before this closer fits one of its kind, so a later one need not look there.
        if let Some(entry) = self.floors.get_mut(slot) {
            *entry = closer;
        }
        (NONE, 0)
    }

    /// Wraps what is between `opener` and `closer` in emphasis.
    fn wrap(&mut self, inlines: &mut Inlines, opener: usize, closer: usize, consume: usize) {
        for d in [opener, closer] {
            if let Some(n) = inlines.nodes.get_mut(d) {
                n.length = n.length.saturating_sub(consume);
                n.seg.stop = n.seg.start + n.length;
            }
        }
        let strike = inlines.nodes.get(opener).map(|n| n.char).unwrap_or(0) == b'~';
        let node = inlines.add(if strike { Kind::Strikethrough } else { Kind::Emphasis }, Seg::new(0, 0));
        if let Some(n) = inlines.nodes.get_mut(node) {
            n.level = consume as u8;
        }
        let parent = inlines.tree.parent(opener);
        let mut child = inlines.tree.next(opener);
        while child != NONE && child != closer {
            let next = inlines.tree.next(child);
            inlines.tree.append(node, child);
            child = next;
        }
        inlines.tree.insert_after(parent, opener, node);
        let mut d = inlines.nodes.get(opener).map(|n| n.next_delimiter).unwrap_or(NONE);
        while d != NONE && d != closer {
            let next = inlines.nodes.get(d).map(|n| n.next_delimiter).unwrap_or(NONE);
            self.remove_delimiter(inlines, d);
            d = next;
        }
    }

    /// Pairs the delimiters after `bottom` into emphasis, and makes text of those left over. `in_link` says that
    /// a link's text is being closed, where a single delimiter is not looked at.
    fn process_delimiters(&mut self, inlines: &mut Inlines, bottom: usize, in_link: bool) {
        let last = self.last_delimiter;
        if last == NONE {
            return;
        }
        // A floor holds for one call: what it rules out depends on `bottom`.
        self.floors = [0; 18];
        let bottom = if bottom != NONE && inlines.tree.parent(bottom) == NONE { NONE } else { bottom };
        let mut closer = if bottom == NONE {
            self.first_delimiter
        } else {
            inlines.nodes.get(bottom).map(|n| n.next_delimiter).unwrap_or(NONE)
        };
        if in_link && (bottom == last || closer == last) {
            closer = NONE;
        }
        while closer != NONE {
            let (can_close, next) = match inlines.nodes.get(closer) {
                Some(n) => (n.can_close, n.next_delimiter),
                None => break,
            };
            if !can_close {
                closer = next;
                continue;
            }
            let (opener, consume) = self.find_opener(inlines, closer, bottom);
            if opener == NONE {
                // goldmark makes text of a closer here if it can't open either. It becomes text at the end anyway.
                closer = next;
                continue;
            }
            self.wrap(inlines, opener, closer, consume);
            if inlines.nodes.get(opener).map(|n| n.length).unwrap_or(0) == 0 {
                self.remove_delimiter(inlines, opener);
            }
            if inlines.nodes.get(closer).map(|n| n.length).unwrap_or(0) == 0 {
                let next = inlines.nodes.get(closer).map(|n| n.next_delimiter).unwrap_or(NONE);
                self.remove_delimiter(inlines, closer);
                closer = next;
            }
        }
        self.clear_delimiters(inlines, bottom);
    }

    /// Makes text of the labels that never became links.
    fn close_labels(&mut self, inlines: &mut Inlines) {
        let labels = std::mem::take(&mut self.labels);
        for &label in labels.iter() {
            let seg = inlines.seg(label);
            let text = inlines.add(Kind::Text, seg);
            let parent = inlines.tree.parent(label);
            inlines.tree.replace(parent, label, text);
        }
    }

    fn open_label(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>, image: bool) -> usize {
        let pos = block.pos();
        let seg = if image { Seg::new(pos.start, pos.start + 2) } else { Seg::new(pos.start, pos.start + 1) };
        block.advance(if image { 2 } else { 1 });
        let node = inlines.add(Kind::Label, seg);
        if let Some(n) = inlines.nodes.get_mut(node) {
            n.flag = image;
            n.bottom = self.last_delimiter;
        }
        self.labels.push(node);
        node
    }

    /// Gives up on the label `label`, which becomes text.
    fn drop_label(&mut self, inlines: &mut Inlines, label: usize) -> usize {
        let seg = inlines.seg(label);
        inlines.merge_or_replace(label, seg);
        NONE
    }

    fn link(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>) -> usize {
        let line = match block.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        match line.at(0) {
            Some(b'!') => {
                if line.at(1) == Some(b'[') {
                    return self.open_label(inlines, block, true);
                }
                return NONE;
            }
            Some(b'[') => return self.open_label(inlines, block, false),
            _ => {}
        }
        let closing = block.pos();
        let label = match self.labels.pop() {
            Some(label) => label,
            None => return NONE,
        };
        block.advance(1);
        let (label_seg, image) = match inlines.nodes.get(label) {
            Some(n) => (n.seg, n.flag),
            None => return NONE,
        };
        if let (Some(&first), Some(&last)) = (self.labels.first(), self.labels.last()) {
            if inlines.seg(last).stop.saturating_sub(inlines.seg(first).start) > 998 {
                return self.drop_label(inlines, label);
            }
        }
        if !image && self.last_link > label {
            return self.drop_label(inlines, label);
        }
        let after = block.mark();
        let mut target: Option<Target> = None;
        match block.peek() {
            Some(b'(') => target = self.inline_target(block),
            Some(b'[') => match self.full_reference(block, label_seg) {
                Looked::Found(found) => target = Some(found),
                Looked::Missing => return self.drop_label(inlines, label),
                Looked::NoLabel => {}
            },
            _ => {}
        }
        if target.is_none() {
            block.reset(after);
            let name = match capped_value(block, Seg::new(label_seg.stop, closing.start)) {
                Some(name) => name,
                None => return self.drop_label(inlines, label),
            };
            target = self.reference(&name);
        }
        let target = match target {
            Some(target) => target,
            None => return self.drop_label(inlines, label),
        };
        let bottom = inlines.nodes.get(label).map(|n| n.bottom).unwrap_or(NONE);
        self.process_delimiters(inlines, bottom, true);
        let node = inlines.add(if image { Kind::Image } else { Kind::Link }, Seg::new(0, 0));
        inlines.targets.push(target);
        if let Some(n) = inlines.nodes.get_mut(node) {
            n.target = inlines.targets.len() - 1;
        }
        let parent = inlines.tree.parent(label);
        let mut child = inlines.tree.next(label);
        while child != NONE {
            let next = inlines.tree.next(child);
            inlines.tree.append(node, child);
            child = next;
        }
        inlines.tree.remove(parent, label);
        if !image {
            self.last_link = node;
        }
        node
    }

    /// Reads `(destination "title")` after a link's text.
    fn inline_target(&mut self, block: &mut BlockReader<'a>) -> Option<Target> {
        block.advance(1);
        block.skip_spaces();
        if block.peek() == Some(b')') {
            block.advance(1);
            return Some(Target { destination: Vec::new(), title: None });
        }
        let destination = crate::linkref::destination(block, &mut self.unclosed_angle)?;
        block.skip_spaces();
        if block.peek() == Some(b')') {
            block.advance(1);
            return Some(Target { destination, title: None });
        }
        let title = crate::linkref::title(block)?;
        block.skip_spaces();
        if block.peek() == Some(b')') {
            block.advance(1);
            return Some(Target { destination, title: Some(title) });
        }
        None
    }

    /// Reads `[label]` after a link's text, and looks the label up; an empty one stands for the text itself.
    fn full_reference(&mut self, block: &mut BlockReader<'a>, label_seg: Seg) -> Looked {
        let bracket = block.pos();
        block.advance(1);
        let segs = match block.find_closure(b'[', b']') {
            Some(segs) => segs,
            None => return Looked::NoLabel,
        };
        let mut length = 0usize;
        for seg in segs.iter() {
            length += seg.stop.saturating_sub(seg.start) + seg.pad;
        }
        if length > 2000 {
            return Looked::Missing;
        }
        let mut name = block.values(&segs);
        if crate::util::is_blank(&name) {
            name = match capped_value(block, Seg::new(label_seg.stop, bracket.start.saturating_sub(1))) {
                Some(name) => name,
                None => return Looked::Missing,
            };
        }
        if name.len() > 999 {
            return Looked::Missing;
        }
        match self.reference(&name) {
            Some(target) => Looked::Found(target),
            None => Looked::Missing,
        }
    }

    /// The definition of the reference `label`, while the document may take more of them.
    fn reference(&mut self, label: &[u8]) -> Option<Target> {
        let key = crate::linkref::normalize(label);
        let mut lo = 0usize;
        let mut hi = self.references.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.references.get(mid) {
                Some(reference) if reference.key.as_slice() < key.as_slice() => lo = mid + 1,
                _ => hi = mid,
            }
        }
        match self.references.get(lo) {
            Some(reference) if reference.key == key => {
                let title = reference.title.as_ref().map(|title| title.len()).unwrap_or(0);
                let total = self.expanded.saturating_add(reference.destination.len()).saturating_add(title);
                if total > MAX_EXPANSION && total > self.src.len() {
                    return None;
                }
                self.expanded = total;
                Some(Target { destination: reference.destination.clone(), title: reference.title.clone() })
            }
            _ => None,
        }
    }

    fn linkify(&mut self, inlines: &mut Inlines, block: &mut BlockReader<'a>) -> usize {
        if !self.labels.is_empty() {
            return NONE;
        }
        let found = crate::autolink::bare(block, &mut self.no_email_before);
        let link = match found {
            Some(link) => link,
            None => return NONE,
        };
        let pos = block.pos();
        if link.skip != 0 {
            inlines.merge_or_append(self.root, pos.with_stop(pos.start + 1));
        }
        let start = pos.start + link.skip;
        block.advance(link.skip + link.length);
        let node = inlines.add(Kind::AutoLink, Seg::new(start, start + link.length));
        if let Some(n) = inlines.nodes.get_mut(node) {
            n.flag = link.email;
            n.www = link.www;
        }
        node
    }
}

/// What looking up `[label]` came to.
enum Looked {
    Found(Target),
    /// There is a label and no definition for it, so there is no link.
    Missing,
    /// There is no label, so the link's text may still be one.
    NoLabel,
}

/// The bytes that `seg` covers, unless there are more than 999, which is too long for a label.
fn capped_value(block: &BlockReader, seg: Seg) -> Option<Vec<u8>> {
    if seg.stop.saturating_sub(seg.start) > 4000 {
        // The lines of a paragraph have no indentation left, so a label's bytes are nearly all of its range.
        let value = block.value(Seg::new(seg.start, seg.start + 4000));
        if value.len() > 999 {
            return None;
        }
    }
    let value = block.value(seg);
    if value.len() > 999 {
        return None;
    }
    Some(value)
}
