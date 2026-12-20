//! The first pass: the source's lines become a tree of blocks.

use crate::reader::Reader;
use crate::tree::Forest;
use crate::util::Line;
use crate::util::NONE;
use crate::util::Seg;
use crate::util::first_non_space;
use crate::util::indent_position;
use crate::util::indent_position_padding;
use crate::util::indent_width;
use crate::util::is_space;

/// How deep block quotes and lists may nest. A marker beyond that is text of a paragraph.
pub const MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Document,
    Paragraph,
    /// A paragraph of a tight list, which gets no `<p>`.
    TextBlock,
    Heading,
    Blockquote,
    List,
    ListItem,
    CodeBlock,
    FencedCode,
    HtmlBlock,
    ThematicBreak,
    /// A link reference definition, which renders as nothing.
    LinkRef,
    Table,
    TableHeader,
    TableRow,
    TableCell,
}

pub struct Block {
    pub kind: Kind,
    pub lines: Vec<Seg>,
    /// Whether a blank line comes before the block.
    pub blank_before: bool,
    /// A heading's level, or the kind of an HTML block, 1 to 7.
    pub level: u8,
    /// A list's marker, or a fence's character.
    pub marker: u8,
    pub ordered: bool,
    /// The number that an ordered list starts at.
    pub start: u32,
    pub tight: bool,
    /// The column at which a list item's content starts, or a fence's indentation.
    pub offset: usize,
    /// How many characters a fence has.
    pub fence: usize,
    /// A fenced code block's info string.
    pub info: Option<Seg>,
    /// Whether an HTML block ends with a line of its own, which the renderer counts.
    pub closed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opened {
    Continued,
    New,
    Nothing,
}

/// A link reference definition.
pub struct Reference {
    pub key: Vec<u8>,
    pub destination: Vec<u8>,
    pub title: Option<Vec<u8>>,
    /// Its place among the definitions, where the first of a label counts.
    pub order: usize,
}

pub struct Document<'a> {
    pub src: &'a [u8],
    pub tree: Forest,
    pub blocks: Vec<Block>,
    pub references: Vec<Reference>,
    /// Backslashes before a `|` in a table cell that has a code span, which that span leaves out.
    pub escaped_pipes: Vec<usize>,
    /// How many empty cells the tables got where a row is shorter than its header.
    pub padded_cells: usize,
    opened: Vec<usize>,
    /// Where the line's first byte that is no space or tab is, if it has one.
    offset: Option<usize>,
    skip_list: bool,
    empty_item: bool,
    /// Whether the list item just opened has nothing after its marker, so that nothing more opens on its line.
    leaf_item: bool,
    /// The paragraph that a setext heading takes its text from.
    underlined: usize,
    /// Whether what is left of the line before this one was blank, for each open block that saw it.
    blank_above: Vec<bool>,
    blank_here: Vec<bool>,
}

struct Marker {
    /// How many spaces come before the marker.
    indent: usize,
    /// Where the marker ends.
    end: usize,
    /// Where the item's content starts, unless the line ends at the marker.
    content: Option<usize>,
    ordered: bool,
    number: u32,
    char: u8,
    /// Whether nothing but white space follows the marker.
    blank: bool,
}

/// Reads a list item's marker at the start of `line`.
fn list_marker(line: Line) -> Option<Marker> {
    let mut i = 0usize;
    while line.at(i) == Some(b' ') {
        i += 1;
    }
    if i > 3 {
        return None;
    }
    let indent = i;
    let ordered;
    let mut number = 0u32;
    match line.at(i) {
        Some(b'-') | Some(b'*') | Some(b'+') => {
            i += 1;
            ordered = false;
        }
        Some(_) => {
            while let Some(c) = line.at(i) {
                if !c.is_ascii_digit() {
                    break;
                }
                if i - indent < 9 {
                    number = number * 10 + (c - b'0') as u32;
                }
                i += 1;
            }
            if i == indent || i - indent > 9 {
                return None;
            }
            match line.at(i) {
                Some(b'.') | Some(b')') => i += 1,
                _ => return None,
            }
            ordered = true;
        }
        None => return None,
    }
    let char = line.at(i - 1).unwrap_or(b'-');
    match line.at(i) {
        Some(c) if c != b'\n' => {
            if indent_width(line.from(i), 0).0 == 0 {
                return None;
            }
        }
        _ => {}
    }
    if i >= line.len() {
        return Some(Marker { indent, end: i, content: None, ordered, number, char, blank: true });
    }
    let blank = line.from(i).is_blank();
    Some(Marker { indent, end: i, content: Some(i), ordered, number, char, blank })
}

/// How many columns after its marker a list item's content starts.
fn item_offset(line: Line, marker: &Marker) -> usize {
    match marker.content {
        Some(content) if !marker.blank => {
            let width = indent_width(line.from(content), content).0;
            if width > 4 { 1 } else { width }
        }
        _ => 1,
    }
}

/// Whether `line` is a thematic break.
fn is_thematic_break(line: Line, current: usize) -> bool {
    let (width, pos) = indent_width(line, current);
    if width > 3 {
        return false;
    }
    let mut mark = 0u8;
    let mut count = 0usize;
    let mut i = pos;
    while let Some(c) = line.at(i) {
        i += 1;
        if is_space(c) {
            continue;
        }
        if mark == 0 {
            mark = c;
            count = 1;
            if mark == b'*' || mark == b'-' || mark == b'_' {
                continue;
            }
            return false;
        }
        if c != mark {
            return false;
        }
        count += 1;
    }
    count > 2
}

/// The character of a setext heading's underline, if `line` is one.
fn setext_bar(line: Line) -> Option<u8> {
    let mut start = 0usize;
    while line.at(start) == Some(b' ') {
        start += 1;
    }
    if start > 3 {
        return None;
    }
    let char = match line.at(start) {
        Some(b'=') => b'=',
        Some(b'-') => b'-',
        _ => return None,
    };
    let mut i = start;
    while line.at(i) == Some(char) {
        i += 1;
    }
    if line.from(i).is_blank() {
        return Some(char);
    }
    None
}

impl<'a> Document<'a> {
    pub fn new(src: &'a [u8]) -> Document<'a> {
        let mut doc = Document {
            src,
            tree: Forest::new(),
            blocks: Vec::new(),
            references: Vec::new(),
            escaped_pipes: Vec::new(),
            padded_cells: 0,
            opened: Vec::new(),
            offset: None,
            skip_list: false,
            empty_item: false,
            leaf_item: false,
            underlined: NONE,
            blank_above: Vec::new(),
            blank_here: Vec::new(),
        };
        doc.add(Kind::Document);
        doc
    }

    /// Adds a block that is in no tree yet.
    pub fn add(&mut self, kind: Kind) -> usize {
        self.blocks.push(Block {
            kind,
            lines: Vec::new(),
            blank_before: false,
            level: 0,
            marker: 0,
            ordered: false,
            start: 0,
            tight: true,
            offset: 0,
            fence: 0,
            info: None,
            closed: false,
        });
        self.tree.add()
    }

    pub fn kind(&self, n: usize) -> Kind {
        match self.blocks.get(n) {
            Some(block) => block.kind,
            None => Kind::Document,
        }
    }

    fn is(&self, n: usize, kind: Kind) -> bool {
        match self.blocks.get(n) {
            Some(block) => block.kind == kind,
            None => false,
        }
    }

    pub fn lines(&self, n: usize) -> &[Seg] {
        match self.blocks.get(n) {
            Some(block) => &block.lines,
            None => &[],
        }
    }

    fn push_line(&mut self, n: usize, seg: Seg) {
        if let Some(block) = self.blocks.get_mut(n) {
            block.lines.push(seg);
        }
    }

    fn last_opened(&self) -> usize {
        match self.opened.last() {
            Some(&n) => n,
            None => NONE,
        }
    }

    /// The offset of the last item of the list `list`.
    fn last_offset(&self, list: usize) -> usize {
        match self.blocks.get(self.tree.last(list)) {
            Some(item) => item.offset,
            None => 0,
        }
    }

    /// Puts what the block pass collected in the order in which the later passes look it up.
    pub fn finish(&mut self) {
        // A sort that keeps the order of equal keys, so that the first definition of a label is found first.
        let mut order: usize = 0;
        for reference in self.references.iter_mut() {
            reference.order = order;
            order += 1;
        }
        self.references.sort_by(|a, b| a.key.cmp(&b.key).then(a.order.cmp(&b.order)));
        self.escaped_pipes.sort();
    }

    /// Reads the source into blocks.
    pub fn parse(&mut self, reader: &mut Reader<'a>) {
        loop {
            if !reader.skip_blank_lines() {
                return;
            }
            if self.open(0, true, reader) != Opened::New {
                return;
            }
            reader.advance_line();
            self.blank_above.clear();
            self.blank_here.clear();
            // How many blank lines came last, and whether one more changes nothing.
            let mut blanks = 0usize;
            let mut idle = false;
            loop {
                if self.opened.is_empty() {
                    break;
                }
                let blank = match reader.peek_line() {
                    Some(line) => line.is_blank(),
                    None => false,
                };
                if blank && idle {
                    reader.advance_line();
                    continue;
                }
                if !self.parse_line(reader) {
                    return;
                }
                reader.advance_line();
                blanks = if blank { blanks + 1 } else { 0 };
                idle = blanks >= 2 && self.only_lists_open();
            }
        }
    }

    /// Whether every open block is a list or an item of one. After two blank lines, a third leaves such blocks as
    /// they are, and what the next line is told about the line above it too.
    fn only_lists_open(&self) -> bool {
        for &node in self.opened.iter() {
            let kind = self.kind(node);
            if kind != Kind::List && kind != Kind::ListItem {
                return false;
            }
        }
        true
    }

    /// Whether the line before this one was blank where the open block at `level` read it.
    fn was_blank(&self, level: usize) -> bool {
        if self.blank_above.is_empty() {
            return false;
        }
        let at = if level < self.blank_above.len() { level } else { self.blank_above.len() - 1 };
        self.blank_above.get(at).copied().unwrap_or(false)
    }

    /// Offers one line to the open blocks. False at the end of the source, where it closes them all.
    fn parse_line(&mut self, reader: &mut Reader<'a>) -> bool {
        let count = self.opened.len();
        let mut last_index = count as i64 - 1;
        self.blank_here.clear();
        let mut i = 0usize;
        while i < count {
            let node = self.opened.get(i).copied().unwrap_or(NONE);
            let line = match reader.peek_line() {
                Some(line) => line,
                None => {
                    self.close(last_index, 0);
                    reader.advance_line();
                    return false;
                }
            };
            self.blank_here.push(line.is_blank());
            if !self.is(node, Kind::Paragraph) {
                let (goes_on, children) = self.go_on(node, reader);
                if goes_on {
                    if children && i as i64 == last_index {
                        let blank = self.was_blank(i + 1);
                        self.open(node, blank, reader);
                        break;
                    }
                    i += 1;
                    continue;
                }
            }
            let blank = self.was_blank(i);
            let parent = if i == 0 { 0 } else { self.opened.get(i - 1).copied().unwrap_or(0) };
            let last_node = self.last_opened();
            let result = self.open(parent, blank, reader);
            if result != Opened::Continued {
                if self.opened.get(last_index as usize).copied() != Some(last_node) {
                    last_index -= 1;
                }
                self.close(last_index, i);
            }
            break;
        }
        std::mem::swap(&mut self.blank_above, &mut self.blank_here);
        true
    }

    /// Closes the open blocks from the one at `from` down to the one at `to`.
    fn close(&mut self, from: i64, to: usize) {
        let mut i = from;
        while i >= to as i64 {
            let node = self.opened.get(i as usize).copied().unwrap_or(NONE);
            if self.is(node, Kind::Paragraph) && self.tree.parent(node) != NONE {
                self.transform_paragraph(node);
            }
            if self.tree.parent(node) != NONE {
                self.close_block(node);
            }
            i -= 1;
        }
        if from >= to as i64 && (from as usize) < self.opened.len() {
            self.opened.drain(to..from as usize + 1);
        }
    }

    /// Runs what may turn a paragraph into something else. True if the paragraph is gone.
    fn transform_paragraph(&mut self, node: usize) -> bool {
        crate::linkref::transform(self, node);
        if self.tree.parent(node) == NONE {
            return true;
        }
        crate::table::transform(self, node);
        self.tree.parent(node) == NONE
    }

    /// Opens the blocks that start at the reader's position, under `parent`.
    fn open(&mut self, parent: usize, blank: bool, reader: &mut Reader<'a>) -> Opened {
        let mut parent = parent;
        let mut result = Opened::Nothing;
        let mut last = self.last_opened();
        let mut continuable = self.is(last, Kind::Paragraph);
        'retry: loop {
            let line = match reader.peek_line() {
                Some(line) => line,
                None => break,
            };
            let (width, pos) = indent_width(line, reader.line_offset());
            self.offset = if width >= line.len() { None } else { Some(pos) };
            if line.at(0) == Some(b'\n') {
                break;
            }
            let trigger = line.at(pos).unwrap_or(0);
            let mut step = 0usize;
            loop {
                let parser = match parser_for(trigger, step) {
                    Some(parser) => parser,
                    None => break 'retry,
                };
                step += 1;
                if continuable && result == Opened::Nothing && !parser.interrupts() {
                    continue;
                }
                if width > 3 && parser != Parser::Code {
                    continue;
                }
                last = self.last_opened();
                let node = self.try_open(parser, parent, reader);
                if node == NONE {
                    continue;
                }
                if parser == Parser::Setext && last != NONE && last == self.tree.last(parent) {
                    self.close_block(last);
                    self.opened.pop();
                    if self.transform_paragraph(last) {
                        continuable = false;
                        continue 'retry;
                    }
                }
                if let Some(block) = self.blocks.get_mut(node) {
                    block.blank_before = blank;
                }
                self.tree.append(parent, node);
                result = Opened::New;
                self.opened.push(node);
                if parser.has_children() && !(parser == Parser::Item && self.leaf_item) {
                    parent = node;
                    continue 'retry;
                }
                break 'retry;
            }
        }
        if result == Opened::Nothing && continuable {
            let (goes_on, _) = self.go_on(last, reader);
            if goes_on {
                result = Opened::Continued;
            }
        }
        result
    }

    fn try_open(&mut self, parser: Parser, parent: usize, reader: &mut Reader<'a>) -> usize {
        match parser {
            Parser::Setext => self.open_setext(parent, reader),
            Parser::Break => self.open_break(reader),
            Parser::List => self.open_list(parent, reader),
            Parser::Item => self.open_item(parent, reader),
            Parser::Code => self.open_code(reader),
            Parser::Atx => self.open_atx(reader),
            Parser::Fence => self.open_fence(reader),
            Parser::Quote => self.open_quote(reader),
            Parser::Html => self.open_html(reader),
            Parser::Paragraph => self.open_paragraph(reader),
        }
    }

    /// Offers the line to an open block. Says whether the block goes on, and whether it may then have children.
    fn go_on(&mut self, node: usize, reader: &mut Reader<'a>) -> (bool, bool) {
        match self.kind(node) {
            Kind::Paragraph => (self.continue_paragraph(node, reader), false),
            Kind::Blockquote => {
                let on = quote_marker(reader);
                (on, on)
            }
            Kind::List => {
                let on = self.continue_list(node, reader);
                (on, on)
            }
            Kind::ListItem => {
                let on = self.continue_item(node, reader);
                (on, on)
            }
            Kind::CodeBlock => (self.continue_code(node, reader), false),
            Kind::FencedCode => (self.continue_fence(node, reader), false),
            Kind::HtmlBlock => (self.continue_html(node, reader), false),
            _ => (false, false),
        }
    }

    fn close_block(&mut self, node: usize) {
        match self.kind(node) {
            Kind::Paragraph => self.close_paragraph(node),
            Kind::Heading => self.close_heading(node),
            Kind::List => self.close_list(node),
            Kind::CodeBlock => self.close_code(node),
            _ => {}
        }
    }

    fn open_paragraph(&mut self, reader: &mut Reader<'a>) -> usize {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        if line.is_blank() {
            return NONE;
        }
        let node = self.add(Kind::Paragraph);
        self.push_line(node, reader.pos);
        reader.advance_to_eol();
        node
    }

    fn continue_paragraph(&mut self, node: usize, reader: &mut Reader<'a>) -> bool {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        if line.is_blank() {
            return false;
        }
        self.push_line(node, reader.pos);
        reader.advance_to_eol();
        true
    }

    fn close_paragraph(&mut self, node: usize) {
        let src = self.src;
        let mut empty = true;
        if let Some(block) = self.blocks.get_mut(node) {
            for line in block.lines.iter_mut() {
                *line = line.trim_left_space(src);
            }
            if let Some(line) = block.lines.last_mut() {
                *line = line.trim_right_space(src);
                empty = false;
            }
        }
        if empty {
            self.tree.detach(node);
        }
    }

    fn open_setext(&mut self, parent: usize, reader: &mut Reader<'a>) -> usize {
        let last = self.last_opened();
        if !self.is(last, Kind::Paragraph) || self.tree.parent(last) != parent {
            return NONE;
        }
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let char = match setext_bar(line) {
            Some(char) => char,
            None => return NONE,
        };
        let node = self.add(Kind::Heading);
        if let Some(block) = self.blocks.get_mut(node) {
            block.level = if char == b'-' { 2 } else { 1 };
            block.lines.push(reader.pos);
            block.marker = char;
        }
        self.underlined = last;
        node
    }

    /// Gives a setext heading the lines of the paragraph above it. An ATX heading has its line already.
    fn close_heading(&mut self, node: usize) {
        if self.blocks.get(node).map(|block| block.marker).unwrap_or(0) == 0 {
            return;
        }
        let paragraph = self.underlined;
        self.underlined = NONE;
        let bar = match self.lines(node).first() {
            Some(seg) => seg.trim_left_space(self.src),
            None => return,
        };
        let text: Vec<Seg> = self.lines(paragraph).to_vec();
        if text.is_empty() {
            // The paragraph held link reference definitions alone, so the underline is text.
            let parent = self.tree.parent(node);
            let next = self.tree.next(node);
            if next == NONE || !self.is(next, Kind::Paragraph) {
                let para = self.add(Kind::Paragraph);
                self.push_line(para, bar);
                self.tree.insert_after(parent, node, para);
            } else if let Some(block) = self.blocks.get_mut(next) {
                block.lines.insert(0, bar);
            }
            self.tree.remove(parent, node);
            return;
        }
        let blank = self.blocks.get(paragraph).map(|block| block.blank_before).unwrap_or(false);
        if let Some(block) = self.blocks.get_mut(node) {
            block.lines = text;
            block.blank_before = blank;
        }
        self.tree.detach(paragraph);
    }

    fn open_break(&mut self, reader: &mut Reader<'a>) -> usize {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        if !is_thematic_break(line, reader.line_offset()) {
            return NONE;
        }
        reader.advance_to_eol();
        self.add(Kind::ThematicBreak)
    }

    fn open_list(&mut self, parent: usize, reader: &mut Reader<'a>) -> usize {
        let last = self.last_opened();
        if self.is(last, Kind::List) || self.skip_list {
            self.skip_list = false;
            return NONE;
        }
        if self.opened.len() + 2 > MAX_DEPTH {
            return NONE;
        }
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let marker = match list_marker(line) {
            Some(marker) => marker,
            None => return NONE,
        };
        if self.is(last, Kind::Paragraph) && self.tree.parent(last) == parent {
            if marker.ordered && marker.number != 1 {
                return NONE;
            }
            if marker.blank {
                return NONE;
            }
        }
        let node = self.add(Kind::List);
        if let Some(block) = self.blocks.get_mut(node) {
            block.marker = marker.char;
            block.ordered = marker.ordered;
            block.start = marker.number;
        }
        self.empty_item = false;
        node
    }

    fn continue_list(&mut self, node: usize, reader: &mut Reader<'a>) -> bool {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        let last_is_empty = self.tree.count(self.tree.last(node)) == 0;
        if line.is_blank() {
            if last_is_empty {
                self.empty_item = true;
            }
            return true;
        }
        let offset = self.last_offset(node);
        let indent = indent_width(line, reader.line_offset()).0;
        if indent < offset || last_is_empty {
            if indent < 4 {
                if let Some(marker) = list_marker(line) {
                    if (marker.indent as i64) - (offset as i64) < 4 {
                        return self.continue_list_with(node, line, &marker);
                    }
                }
            }
            if !last_is_empty {
                return false;
            }
        }
        if last_is_empty && indent < offset {
            return false;
        }
        !self.empty_item
    }

    /// Whether a line that starts with a marker goes on with the list `node`.
    fn continue_list_with(&mut self, node: usize, line: Line, marker: &Marker) -> bool {
        let (char, ordered) = match self.blocks.get(node) {
            Some(block) => (block.marker, block.ordered),
            None => return false,
        };
        if marker.char != char || marker.ordered != ordered {
            return false;
        }
        let rest = line.from(marker.end.saturating_sub(1));
        if is_thematic_break(rest, 0) {
            let heading = self.is(self.last_opened(), Kind::Paragraph) && setext_bar(rest) == Some(b'-');
            if !heading {
                return false;
            }
        }
        true
    }

    /// Decides whether the list is tight, and takes the `<p>` off the paragraphs of one that is.
    fn close_list(&mut self, node: usize) {
        let mut tight = true;
        let first = self.tree.first(node);
        let mut item = first;
        while item != NONE && tight {
            let head = self.tree.first(item);
            if head != NONE && head != self.tree.last(item) {
                let mut child = self.tree.next(head);
                while child != NONE {
                    if self.blocks.get(child).map(|block| block.blank_before).unwrap_or(false) {
                        tight = false;
                        break;
                    }
                    child = self.tree.next(child);
                }
            }
            if item != first && self.blocks.get(item).map(|block| block.blank_before).unwrap_or(false) {
                tight = false;
            }
            item = self.tree.next(item);
        }
        if let Some(block) = self.blocks.get_mut(node) {
            block.tight = tight;
        }
        if !tight {
            return;
        }
        let mut item = first;
        while item != NONE {
            let mut child = self.tree.first(item);
            while child != NONE {
                if let Some(block) = self.blocks.get_mut(child) {
                    if block.kind == Kind::Paragraph {
                        block.kind = Kind::TextBlock;
                    }
                }
                child = self.tree.next(child);
            }
            item = self.tree.next(item);
        }
    }

    fn open_item(&mut self, parent: usize, reader: &mut Reader<'a>) -> usize {
        if !self.is(parent, Kind::List) {
            return NONE;
        }
        let offset = self.last_offset(parent);
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let marker = match list_marker(line) {
            Some(marker) => marker,
            None => return NONE,
        };
        if (marker.indent as i64) - (offset as i64) > 3 {
            return NONE;
        }
        self.empty_item = false;
        let width = item_offset(line, &marker);
        let node = self.add(Kind::ListItem);
        if let Some(block) = self.blocks.get_mut(node) {
            block.offset = marker.end + width;
        }
        let content = match marker.content {
            Some(content) if !marker.blank => content,
            _ => {
                self.leaf_item = true;
                return node;
            }
        };
        self.leaf_item = false;
        if let Some((pos, padding)) = indent_position(line.from(content), content, width) {
            let child = (marker.end as i64 + pos).max(0) as usize;
            reader.advance_and_set_padding(child, padding);
        }
        node
    }

    fn continue_item(&mut self, node: usize, reader: &mut Reader<'a>) -> bool {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        if line.is_blank() {
            reader.advance_to_eol();
            return true;
        }
        let offset = self.last_offset(self.tree.parent(node));
        let is_empty = self.tree.count(node) == 0 && self.empty_item;
        let indent = indent_width(line, reader.line_offset()).0;
        if (is_empty || indent < offset) && indent < 4 {
            if list_marker(line).is_some() {
                self.skip_list = true;
                return false;
            }
            if !is_empty {
                return false;
            }
        }
        match indent_position(line, reader.line_offset(), offset) {
            Some((pos, padding)) => reader.advance_and_set_padding(pos.max(0) as usize, padding),
            // A line of an item with a wide marker, indented by four columns or more and yet too little, goes
            // on with the item's paragraph, which goldmark gets at by stepping back.
            None => reader.step_back(),
        }
        true
    }

    /// The segment of a line of code that the reader is at, with a tab that the indentation cut put back whole.
    fn code_line(&self, reader: &Reader<'a>, seg: Seg, indent: usize) -> Seg {
        let mut seg = seg;
        if seg.pad != 0 && reader.pos.start > 0 {
            if reader.line_offset() + indent == reader.offset_before() {
                seg.pad = 0;
                seg.start = seg.start.saturating_sub(1);
            }
        }
        seg.newline = true;
        seg
    }

    fn open_code(&mut self, reader: &mut Reader<'a>) -> usize {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let (pos, padding) = match indent_position(line, reader.line_offset(), 4) {
            Some(found) => found,
            None => return NONE,
        };
        if line.is_blank() {
            return NONE;
        }
        let node = self.add(Kind::CodeBlock);
        reader.advance_and_set_padding(pos.max(0) as usize, padding);
        let seg = self.code_line(reader, reader.pos, 0);
        self.push_line(node, seg);
        reader.advance_to_eol();
        node
    }

    fn continue_code(&mut self, node: usize, reader: &mut Reader<'a>) -> bool {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        if line.is_blank() {
            let seg = reader.pos.trim_left_space_width(4, self.src);
            self.push_line(node, seg);
            return true;
        }
        let (pos, padding) = match indent_position(line, reader.line_offset(), 4) {
            Some(found) => found,
            None => return false,
        };
        reader.advance_and_set_padding(pos.max(0) as usize, padding);
        let seg = self.code_line(reader, reader.pos, 0);
        self.push_line(node, seg);
        reader.advance_to_eol();
        true
    }

    /// Drops the blank lines at the end of an indented code block.
    fn close_code(&mut self, node: usize) {
        let src = self.src;
        if let Some(block) = self.blocks.get_mut(node) {
            while let Some(seg) = block.lines.last() {
                if !seg.line(src).is_blank() {
                    break;
                }
                block.lines.pop();
            }
        }
    }

    fn open_atx(&mut self, reader: &mut Reader<'a>) -> usize {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let pos = match self.offset {
            Some(pos) => pos,
            None => return NONE,
        };
        let mut i = pos;
        while line.at(i) == Some(b'#') {
            i += 1;
        }
        let level = i - pos;
        if level == 0 || level > 6 {
            return NONE;
        }
        if i == line.len() {
            let node = self.add(Kind::Heading);
            if let Some(block) = self.blocks.get_mut(node) {
                block.level = level as u8;
            }
            return node;
        }
        let spaces = line.from(i).left_space_len();
        if spaces == 0 {
            return NONE;
        }
        let seg = reader.pos;
        let mut start = i + spaces;
        if start > line.len() - 1 {
            start = line.len() - 1;
        }
        let node = self.add(Kind::Heading);
        if let Some(block) = self.blocks.get_mut(node) {
            block.level = level as u8;
        }
        let from = (seg.start + start).saturating_sub(seg.pad);
        let to = (seg.start + line.len()).saturating_sub(seg.pad);
        let text = Seg::new(from, to).trim_right_space(self.src);
        reader.advance_to_eol();
        let bytes = text.raw(self.src);
        if bytes.is_empty() {
            return node;
        }
        let mut stop = bytes.len();
        let mut j = stop - 1;
        while j > 0 && bytes.get(j).copied() == Some(b'#') {
            j -= 1;
        }
        if j == 0 && bytes.first().copied() == Some(b'#') {
            return node;
        }
        if j != stop - 1 && bytes.get(j).copied().map(is_space).unwrap_or(false) {
            stop = j;
            stop -= crate::util::right_space_len(crate::util::sub(bytes, 0, stop));
        }
        self.push_line(node, Seg::new(text.start, text.start + stop));
        node
    }

    fn open_fence(&mut self, reader: &mut Reader<'a>) -> usize {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let pos = match self.offset {
            Some(pos) => pos,
            None => return NONE,
        };
        let char = match line.at(pos) {
            Some(c) if c == b'`' || c == b'~' => c,
            _ => return NONE,
        };
        let mut i = pos;
        while line.at(i) == Some(char) {
            i += 1;
        }
        let length = i - pos;
        if length < 3 {
            return NONE;
        }
        let seg = reader.pos;
        let mut info: Option<Seg> = None;
        if i + 1 < line.len() {
            let rest = line.from(i);
            let left = rest.left_space_len();
            let right = rest.right_space_len();
            if left + right < rest.len() {
                let start = (seg.start + i + left).saturating_sub(seg.pad);
                let stop = seg.stop.saturating_sub(right);
                let value = Seg::new(start, stop);
                if char == b'`' && value.raw(self.src).contains(&b'`') {
                    return NONE;
                }
                if start != stop {
                    info = Some(value);
                }
            }
        }
        let node = self.add(Kind::FencedCode);
        if let Some(block) = self.blocks.get_mut(node) {
            block.marker = char;
            block.offset = pos;
            block.fence = length;
            block.info = info;
        }
        node
    }

    fn continue_fence(&mut self, node: usize, reader: &mut Reader<'a>) -> bool {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        let (char, indent, length) = match self.blocks.get(node) {
            Some(block) => (block.marker, block.offset, block.fence),
            None => return false,
        };
        let seg = reader.pos;
        let (width, pos) = indent_width(line, reader.line_offset());
        if width < 4 {
            let mut i = pos;
            while line.at(i) == Some(char) {
                i += 1;
            }
            if i - pos >= length && line.from(i).is_blank() {
                reader.advance_to_eol();
                return false;
            }
        }
        let (pos, padding) = match indent_position_padding(line, reader.line_offset(), seg.pad, indent) {
            Some(found) => found,
            None => (first_non_space(line).unwrap_or(0) as i64 - seg.pad as i64, 0),
        };
        let start = (seg.start as i64 + pos).max(0) as usize;
        let mut code = Seg::padded(start, seg.stop, padding);
        code = self.code_line(reader, code, indent);
        self.push_line(node, code);
        reader.advance_to_eol();
        true
    }

    fn open_quote(&mut self, reader: &mut Reader<'a>) -> usize {
        if self.opened.len() + 1 > MAX_DEPTH {
            return NONE;
        }
        if quote_marker(reader) {
            return self.add(Kind::Blockquote);
        }
        NONE
    }

    fn open_html(&mut self, reader: &mut Reader<'a>) -> usize {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return NONE,
        };
        let after_paragraph = self.is(self.last_opened(), Kind::Paragraph);
        let kind = crate::html::block_start(line, after_paragraph);
        if kind == 0 {
            return NONE;
        }
        let node = self.add(Kind::HtmlBlock);
        if let Some(block) = self.blocks.get_mut(node) {
            block.level = kind;
            block.lines.push(reader.pos);
        }
        reader.advance_to_eol();
        node
    }

    fn continue_html(&mut self, node: usize, reader: &mut Reader<'a>) -> bool {
        let line = match reader.peek_line() {
            Some(line) => line,
            None => return false,
        };
        let kind = self.blocks.get(node).map(|block| block.level).unwrap_or(0);
        if kind >= 6 {
            if line.is_blank() {
                return false;
            }
        } else {
            let lines = self.lines(node);
            if lines.len() == 1 {
                if let Some(first) = lines.first() {
                    if crate::html::block_end(first.line(self.src), kind) {
                        return false;
                    }
                }
            }
            if crate::html::block_end(line, kind) {
                if let Some(block) = self.blocks.get_mut(node) {
                    block.closed = true;
                }
                reader.advance_to_eol();
                return false;
            }
        }
        self.push_line(node, reader.pos);
        reader.advance_to_eol();
        true
    }
}

/// Reads a block quote's `>` and the space after it. False if the line has none.
fn quote_marker(reader: &mut Reader) -> bool {
    let line = match reader.peek_line() {
        Some(line) => line,
        None => return false,
    };
    let (width, pos) = indent_width(line, reader.line_offset());
    if width > 3 || line.at(pos) != Some(b'>') {
        return false;
    }
    let pos = pos + 1;
    let next = line.at(pos);
    reader.advance(pos);
    if next == Some(b' ') || next == Some(b'\t') {
        let padding = if next == Some(b'\t') { crate::util::tab_width(reader.line_offset()) - 1 } else { 0 };
        reader.advance_and_set_padding(1, padding);
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parser {
    Setext,
    Break,
    List,
    Item,
    Code,
    Atx,
    Fence,
    Quote,
    Html,
    Paragraph,
}

impl Parser {
    fn interrupts(self) -> bool {
        self != Parser::Code && self != Parser::Paragraph
    }

    fn has_children(self) -> bool {
        self == Parser::List || self == Parser::Item || self == Parser::Quote
    }
}

/// The parsers that a line whose first character is `trigger` may start, in the order in which they are tried.
fn parser_for(trigger: u8, step: usize) -> Option<Parser> {
    let special: &[Parser] = match trigger {
        b'=' => &[Parser::Setext],
        b'-' => &[Parser::Setext, Parser::Break, Parser::List, Parser::Item],
        b'*' => &[Parser::Break, Parser::List, Parser::Item],
        b'_' => &[Parser::Break],
        b'+' | b'0'..=b'9' => &[Parser::List, Parser::Item],
        b'#' => &[Parser::Atx],
        b'~' | b'`' => &[Parser::Fence],
        b'>' => &[Parser::Quote],
        b'<' => &[Parser::Html],
        _ => &[],
    };
    if let Some(parser) = special.get(step) {
        return Some(*parser);
    }
    match step - special.len() {
        0 => Some(Parser::Code),
        1 => Some(Parser::Paragraph),
        _ => None,
    }
}
