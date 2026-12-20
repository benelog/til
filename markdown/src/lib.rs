//! Markdown to HTML that is safe to put into a page as it is.
//!
//! `render` reads CommonMark with GitHub's extensions - tables, strikethrough, task lists and autolinks, bare
//! URLs and addresses included - and ends every line of a paragraph with a `<br>`. It is a port of what goldmark
//! 1.8 does with its GFM extension and hard wraps, followed by what bluemonday's policy for user content lets
//! through, and writes what the two write, byte for byte, but for the differences below.
//!
//! - Raw HTML is left out, blocks and inline tags alike.
//! - A link or an image keeps its URL only if that is relative or has the scheme `http`, `https` or `mailto`,
//!   written as Go's `net/url` writes it, and a link gets `rel="nofollow"`.
//! - A `title`, an `alt` or a code block's language is dropped if it has characters other than letters, numbers,
//!   white space and a few marks.
//! - An ordered list's first number and a table column's alignment are not written.
//!
//! Where it differs from the two:
//!
//! - Block quotes and lists nest `block::MAX_DEPTH` deep, and a marker beyond that is text of a paragraph.
//! - The parentheses in a link's bare destination nest 32 deep, and a destination with more is no link.
//! - The definitions that reference links take add up to 100,000 bytes or to the length of the source, and a
//!   reference beyond that is text. The tables get 65,536 empty cells where rows are shorter than their header,
//!   and a row beyond that stays short.
//! - A link that is left with no attribute is dropped with its `</a>`, where bluemonday, if that link holds an
//!   image that it drops or another link, leaves a `</a>` behind or closes the other link with it.
//!
//! Nothing here panics or recurses on its input: the trees are numbered nodes that loops walk. Where goldmark
//! looks ahead from every marker, and so takes time that grows with the square of a line's or a block's length,
//! this remembers what the look ahead found, to the same result.

mod autolink;
mod block;
mod html;
mod inline;
mod linkref;
mod reader;
mod render;
mod table;
mod tables;
mod tree;
mod unicode;
mod url;
mod util;

use crate::block::Document;
use crate::block::Kind;
use crate::inline::Inlines;
use crate::util::NONE;
use crate::util::Seg;

/// Parses the text of every block that has some, and gives each block's root of inlines by the block's number.
fn parse_inlines(doc: &Document, inlines: &mut Inlines) -> Vec<usize> {
    let mut roots: Vec<usize> = Vec::new();
    roots.resize(doc.blocks.len(), NONE);
    let mut n = doc.tree.first(0);
    while n != NONE {
        let kind = doc.kind(n);
        if kind == Kind::Paragraph || kind == Kind::TextBlock || kind == Kind::Heading || kind == Kind::TableCell {
            let parent = doc.tree.parent(n);
            let checkbox = doc.kind(parent) == Kind::ListItem && doc.tree.first(parent) == n;
            let lines: &[Seg] = doc.lines(n);
            let root = inline::parse(inlines, doc.src, &doc.references, lines, checkbox);
            if let Some(slot) = roots.get_mut(n) {
                *slot = root;
            }
        }
        n = doc.tree.after(0, n, false);
    }
    roots
}

/// Writes a line ending as a single line feed, as an HTML tokenizer reads it.
fn normalize_line_endings(html: Vec<u8>) -> Vec<u8> {
    if !html.contains(&b'\r') {
        return html;
    }
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = html.get(i) {
        i += 1;
        if c != b'\r' {
            out.push(c);
            continue;
        }
        out.push(b'\n');
        if html.get(i).copied() == Some(b'\n') {
            i += 1;
        }
    }
    out
}

/// Renders Markdown as HTML that can go into a page unescaped.
pub fn render(source: &str) -> String {
    let src = source.as_bytes();
    let mut doc = Document::new(src);
    let mut reader = reader::Reader::new(src);
    doc.parse(&mut reader);
    doc.finish();
    let mut inlines = Inlines::new();
    let roots = parse_inlines(&doc, &mut inlines);
    let html = normalize_line_endings(render::Renderer::new(&doc, &inlines, &roots).run());
    match String::from_utf8(html) {
        Ok(html) => html,
        // Every cut is made at an ASCII character, so this is not reached; if it were, the source would still
        // be shown, as text.
        Err(_) => {
            let mut out: Vec<u8> = b"<pre>".to_vec();
            render::escape_into(&mut out, src);
            out.extend_from_slice(b"</pre>\n");
            String::from_utf8(out).unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests;
