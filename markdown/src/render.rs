//! The last pass: the trees become HTML, as goldmark writes it and bluemonday's policy for user content lets it
//! through.

use crate::block::Document;
use crate::block::Kind as BlockKind;
use crate::inline::Inlines;
use crate::inline::Kind;
use crate::inline::Node;
use crate::util::NONE;
use crate::util::Seg;
use crate::util::is_punct;
use crate::util::push_rune;
use crate::util::sub;

/// Appends `text` with the characters escaped that mean something in HTML. A NUL becomes U+FFFD.
pub fn escape_into(out: &mut Vec<u8>, text: &[u8]) {
    for &c in text {
        match c {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'"' => out.extend_from_slice(b"&#34;"),
            b'\'' => out.extend_from_slice(b"&#39;"),
            0 => out.extend_from_slice("\u{fffd}".as_bytes()),
            _ => out.push(c),
        }
    }
}

/// Takes the backslash escapes and the character references out of `text`.
pub fn resolve(text: &[u8]) -> Vec<u8> {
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
        if c == b'&' {
            if let Some((cp, end)) = crate::url::numeric_reference(text, i, true) {
                push_rune(&mut out, cp);
                i = end;
                continue;
            }
            if let Some((chars, end)) = crate::url::named_reference(text, i) {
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

/// Whether bluemonday lets `text` be a `title` or an `alt`: letters, numbers, white space and a few marks.
fn is_plain(text: &[u8]) -> bool {
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c < 0x80 {
            let ok = c.is_ascii_alphanumeric()
                || matches!(c, b' ' | b'\t' | b'\n' | 0x0c | b'\r')
                || matches!(c, b'-' | b'_' | b'\'' | b',' | b'[' | b']' | b'!' | b'.' | b'/' | b'\\' | b'(' | b')');
            if !ok {
                return false;
            }
            i += 1;
            continue;
        }
        let (cp, len) = crate::util::decode(text, i);
        if !crate::unicode::is_letter_or_number(cp) {
            return false;
        }
        i += len;
    }
    true
}

/// Whether bluemonday lets `text` be a `class`: letters, numbers, white space, `_` and `-`, and not empty.
fn is_class(text: &[u8]) -> bool {
    let mut i = 0usize;
    while let Some(&c) = text.get(i) {
        if c < 0x80 {
            let ok = c.is_ascii_alphanumeric() || matches!(c, b' ' | b'\t' | b'\n' | 0x0c | b'\r' | b'_' | b'-');
            if !ok {
                return false;
            }
            i += 1;
            continue;
        }
        let (cp, len) = crate::util::decode(text, i);
        if !crate::unicode::is_letter_or_number(cp) {
            return false;
        }
        i += len;
    }
    !text.is_empty()
}

pub struct Renderer<'a> {
    doc: &'a Document<'a>,
    inlines: &'a Inlines,
    /// The root of each block's inlines, by the block's number.
    roots: &'a [usize],
    out: Vec<u8>,
    /// Whether each link that is open got its `<a>`.
    links: Vec<bool>,
    /// Whether a table cell is being written, where a code span leaves out the backslash before a `|`.
    in_cell: bool,
}

impl<'a> Renderer<'a> {
    pub fn new(doc: &'a Document<'a>, inlines: &'a Inlines, roots: &'a [usize]) -> Renderer<'a> {
        Renderer { doc, inlines, roots, out: Vec::new(), links: Vec::new(), in_cell: false }
    }

    /// Writes the document, and gives the HTML.
    pub fn run(mut self) -> Vec<u8> {
        let doc = self.doc;
        let tree = &doc.tree;
        let mut n = tree.first(0);
        while n != NONE {
            self.enter_block(n);
            let child = tree.first(n);
            if child != NONE {
                n = child;
                continue;
            }
            loop {
                self.leave_block(n);
                let next = tree.next(n);
                if next != NONE {
                    n = next;
                    break;
                }
                n = tree.parent(n);
                if n == 0 || n == NONE {
                    return self.out;
                }
            }
        }
        self.out
    }

    fn put(&mut self, text: &[u8]) {
        self.out.extend_from_slice(text);
    }

    fn heading_tag(&mut self, n: usize, open: bool) {
        let level = self.doc.blocks.get(n).map(|block| block.level).unwrap_or(1);
        self.put(if open { b"<h" } else { b"</h" });
        self.out.push(b'0' + level.min(6));
        self.put(if open { b">" } else { b">\n" });
    }

    fn enter_block(&mut self, n: usize) {
        let doc = self.doc;
        let tree = &doc.tree;
        match self.doc.kind(n) {
            BlockKind::Paragraph => {
                self.put(b"<p>");
                self.inline_content(n);
            }
            BlockKind::TextBlock => self.inline_content(n),
            BlockKind::Heading => {
                self.heading_tag(n, true);
                self.inline_content(n);
            }
            BlockKind::Blockquote => self.put(b"<blockquote>\n"),
            BlockKind::List => {
                let ordered = self.doc.blocks.get(n).map(|block| block.ordered).unwrap_or(false);
                // bluemonday takes an ordered list's `start` off.
                self.put(if ordered { b"<ol>\n" } else { b"<ul>\n" });
            }
            BlockKind::ListItem => {
                self.put(b"<li>");
                let first = tree.first(n);
                if first != NONE && self.doc.kind(first) != BlockKind::TextBlock {
                    self.put(b"\n");
                }
            }
            BlockKind::CodeBlock => {
                self.put(b"<pre><code>");
                self.code_lines(n);
            }
            BlockKind::FencedCode => {
                self.put(b"<pre><code");
                self.language(n);
                self.put(b">");
                self.code_lines(n);
            }
            // goldmark writes a comment in place of raw HTML, and bluemonday leaves the line's end.
            BlockKind::HtmlBlock => self.put(b"\n"),
            BlockKind::ThematicBreak => self.put(b"<hr>\n"),
            BlockKind::Table => self.put(b"<table>\n"),
            BlockKind::TableHeader => self.put(b"<thead>\n<tr>\n"),
            BlockKind::TableRow => self.put(b"<tr>\n"),
            BlockKind::TableCell => {
                // A column's alignment is a `style`, which bluemonday takes off.
                let header = self.doc.kind(tree.parent(n)) == BlockKind::TableHeader;
                self.put(if header { b"<th>" } else { b"<td>" });
                self.inline_content(n);
            }
            BlockKind::Document | BlockKind::LinkRef => {}
        }
    }

    fn leave_block(&mut self, n: usize) {
        let doc = self.doc;
        let tree = &doc.tree;
        match self.doc.kind(n) {
            BlockKind::Paragraph => self.put(b"</p>\n"),
            BlockKind::TextBlock => {
                let root = self.roots.get(n).copied().unwrap_or(NONE);
                if tree.next(n) != NONE && self.inlines.tree.first(root) != NONE {
                    self.put(b"\n");
                }
            }
            BlockKind::Heading => self.heading_tag(n, false),
            BlockKind::Blockquote => self.put(b"</blockquote>\n"),
            BlockKind::List => {
                let ordered = self.doc.blocks.get(n).map(|block| block.ordered).unwrap_or(false);
                self.put(if ordered { b"</ol>\n" } else { b"</ul>\n" });
            }
            BlockKind::ListItem => self.put(b"</li>\n"),
            BlockKind::CodeBlock | BlockKind::FencedCode => self.put(b"</code></pre>\n"),
            BlockKind::HtmlBlock => {
                if self.doc.blocks.get(n).map(|block| block.closed).unwrap_or(false) {
                    self.put(b"\n");
                }
            }
            BlockKind::Table => self.put(b"</table>\n"),
            BlockKind::TableHeader => {
                self.put(b"</tr>\n</thead>\n");
                if tree.next(n) != NONE {
                    self.put(b"<tbody>\n");
                }
            }
            BlockKind::TableRow => {
                self.put(b"</tr>\n");
                if tree.next(n) == NONE {
                    self.put(b"</tbody>\n");
                }
            }
            BlockKind::TableCell => {
                let header = self.doc.kind(tree.parent(n)) == BlockKind::TableHeader;
                self.put(if header { b"</th>\n" } else { b"</td>\n" });
            }
            BlockKind::Document | BlockKind::LinkRef | BlockKind::ThematicBreak => {}
        }
    }

    /// Writes the lines of a code block.
    fn code_lines(&mut self, n: usize) {
        let src = self.doc.src;
        for seg in self.doc.lines(n) {
            let mut i = 0usize;
            while i < seg.pad {
                self.out.push(b' ');
                i += 1;
            }
            let bytes = seg.raw(src);
            escape_into(&mut self.out, bytes);
            if seg.newline && bytes.last().copied() != Some(b'\n') && (seg.pad != 0 || !bytes.is_empty()) {
                self.out.push(b'\n');
            }
        }
    }

    /// Writes the `class` that names a fenced code block's language, if bluemonday lets it be one.
    fn language(&mut self, n: usize) {
        let info = match self.doc.blocks.get(n).and_then(|block| block.info) {
            Some(info) => info.raw(self.doc.src),
            None => return,
        };
        let end = crate::util::find_byte(info, b' ').unwrap_or(info.len());
        let mut class: Vec<u8> = b"language-".to_vec();
        class.extend_from_slice(&resolve(sub(info, 0, end)));
        if !is_class(&class) {
            return;
        }
        self.put(b" class=\"");
        escape_into(&mut self.out, &class);
        self.put(b"\"");
    }

    /// Writes the inlines of the block `n`.
    fn inline_content(&mut self, n: usize) {
        let root = self.roots.get(n).copied().unwrap_or(NONE);
        if root == NONE {
            return;
        }
        self.in_cell = self.doc.kind(n) == BlockKind::TableCell;
        let inlines = self.inlines;
        let tree = &inlines.tree;
        let mut cur = tree.first(root);
        while cur != NONE {
            let descend = self.enter_inline(cur);
            let child = if descend { tree.first(cur) } else { NONE };
            if child != NONE {
                cur = child;
                continue;
            }
            loop {
                self.leave_inline(cur);
                let next = tree.next(cur);
                if next != NONE {
                    cur = next;
                    break;
                }
                cur = tree.parent(cur);
                if cur == root || cur == NONE {
                    return;
                }
            }
        }
    }

    fn node(&self, n: usize) -> Option<&'a Node> {
        self.inlines.nodes.get(n)
    }

    /// Writes what an inline starts with. False if its children are written already, or are not to be.
    fn enter_inline(&mut self, n: usize) -> bool {
        let node = match self.node(n) {
            Some(node) => node,
            None => return false,
        };
        match node.kind {
            Kind::Text | Kind::Delimiter | Kind::Label => {
                let text = resolve(node.seg.raw(self.doc.src));
                let mut i = 0usize;
                while i < node.seg.pad {
                    self.out.push(b' ');
                    i += 1;
                }
                escape_into(&mut self.out, &text);
                if node.hard || node.soft {
                    self.put(b"<br>\n");
                }
                false
            }
            Kind::CodeSpan => {
                self.put(b"<code>");
                let mut code: Vec<u8> = Vec::new();
                self.code_span_text(n, &mut code, true);
                escape_into(&mut self.out, &code);
                self.put(b"</code>");
                false
            }
            Kind::Emphasis => {
                self.put(if node.level == 2 { b"<strong>" } else { b"<em>" });
                true
            }
            Kind::Strikethrough => {
                self.put(b"<del>");
                true
            }
            Kind::Link => {
                let shown = self.open_link(node);
                self.links.push(shown);
                true
            }
            Kind::Image => {
                self.image(n, node);
                false
            }
            Kind::AutoLink => {
                self.auto_link(node);
                false
            }
            Kind::Checkbox => {
                self.put(if node.flag {
                    b"<input checked=\"\" disabled=\"\" type=\"checkbox\"> "
                } else {
                    b"<input disabled=\"\" type=\"checkbox\"> "
                });
                false
            }
            Kind::RawHtml | Kind::Root => false,
        }
    }

    fn leave_inline(&mut self, n: usize) {
        let node = match self.node(n) {
            Some(node) => node,
            None => return,
        };
        match node.kind {
            Kind::Emphasis => self.put(if node.level == 2 { b"</strong>" } else { b"</em>" }),
            Kind::Strikethrough => self.put(b"</del>"),
            Kind::Link => {
                if self.links.pop() == Some(true) {
                    self.put(b"</a>");
                }
            }
            _ => {}
        }
    }

    /// Appends the text of the code span `n`. With `join`, a line's end becomes a space.
    fn code_span_text(&self, n: usize, out: &mut Vec<u8>, join: bool) {
        let src = self.doc.src;
        let inlines = self.inlines;
        let tree = &inlines.tree;
        let mut child = tree.first(n);
        while child != NONE {
            let seg = match self.node(child) {
                Some(node) => node.seg,
                None => break,
            };
            let bytes = seg.raw(src);
            let ends_line = join && bytes.last().copied() == Some(b'\n');
            let stop = if ends_line { bytes.len() - 1 } else { bytes.len() };
            let mut i = 0usize;
            while i < stop {
                let c = bytes.get(i).copied().unwrap_or(0);
                // In a table, a backslash before a `|` is there for the table alone.
                if !(c == b'\\' && self.in_cell && self.doc.escaped_pipes.binary_search(&(seg.start + i)).is_ok()) {
                    out.push(c);
                }
                i += 1;
            }
            if ends_line {
                out.push(b' ');
            }
            child = tree.next(child);
        }
    }

    /// Writes a link's `<a>`, with the attributes that bluemonday keeps. False if none is left, and so no tag.
    fn open_link(&mut self, node: &Node) -> bool {
        let target = match self.inlines.targets.get(node.target) {
            Some(target) => target,
            None => return false,
        };
        let href = crate::url::sanitize(&crate::url::escape(&target.destination, true));
        let title = match &target.title {
            Some(title) => {
                let title = resolve(title);
                if is_plain(&title) { Some(title) } else { None }
            }
            None => None,
        };
        if href.is_none() && title.is_none() {
            return false;
        }
        self.put(b"<a");
        if let Some(href) = &href {
            self.attribute(b"href", href);
        }
        if let Some(title) = &title {
            self.attribute(b"title", title);
        }
        if href.is_some() {
            self.put(b" rel=\"nofollow\"");
        }
        self.put(b">");
        true
    }

    fn attribute(&mut self, name: &[u8], value: &[u8]) {
        self.out.push(b' ');
        self.put(name);
        self.put(b"=\"");
        escape_into(&mut self.out, value);
        self.out.push(b'"');
    }

    /// The text of the image `n`, as goldmark writes it into `alt`: the texts inside it, with a line break as
    /// the tag that it is elsewhere.
    fn alt(&self, n: usize) -> Vec<u8> {
        let src = self.doc.src;
        let inlines = self.inlines;
        let tree = &inlines.tree;
        let mut out: Vec<u8> = Vec::new();
        let mut cur = tree.first(n);
        while cur != NONE && cur != n {
            let mut descend = true;
            if let Some(node) = self.node(cur) {
                match node.kind {
                    Kind::Text | Kind::Delimiter | Kind::Label => {
                        out.extend_from_slice(&resolve(node.seg.raw(src)));
                        if node.hard || node.soft {
                            out.extend_from_slice(b"<br>\n");
                        }
                    }
                    Kind::CodeSpan => {
                        self.code_span_text(cur, &mut out, false);
                        descend = false;
                    }
                    _ => {}
                }
            }
            cur = tree.after(n, cur, !descend);
        }
        out
    }

    fn image(&mut self, n: usize, node: &Node) {
        let target = match self.inlines.targets.get(node.target) {
            Some(target) => target,
            None => return,
        };
        let src = crate::url::sanitize(&crate::url::escape(&target.destination, true));
        let alt = self.alt(n);
        let alt = if is_plain(&alt) { Some(alt) } else { None };
        let title = match &target.title {
            Some(title) => {
                let title = resolve(title);
                if is_plain(&title) { Some(title) } else { None }
            }
            None => None,
        };
        if src.is_none() && alt.is_none() && title.is_none() {
            return;
        }
        self.put(b"<img");
        if let Some(src) = &src {
            self.attribute(b"src", src);
        }
        if let Some(alt) = &alt {
            self.attribute(b"alt", alt);
        }
        if let Some(title) = &title {
            self.attribute(b"title", title);
        }
        self.put(b">");
    }

    fn auto_link(&mut self, node: &Node) {
        let label = Seg::new(node.seg.start, node.seg.stop).raw(self.doc.src);
        let mut url: Vec<u8> = Vec::new();
        if node.www {
            url.extend_from_slice(b"http://");
        }
        url.extend_from_slice(label);
        let escaped = crate::url::escape(&url, false);
        let mut href: Vec<u8> = Vec::new();
        if node.flag && !crate::util::starts_with_no_case(&escaped, b"mailto:") {
            href.extend_from_slice(b"mailto:");
        }
        href.extend_from_slice(&escaped);
        let href = crate::url::sanitize(&href);
        if let Some(href) = &href {
            self.put(b"<a");
            self.attribute(b"href", href);
            self.put(b" rel=\"nofollow\">");
        }
        escape_into(&mut self.out, label);
        if href.is_some() {
            self.put(b"</a>");
        }
    }
}
