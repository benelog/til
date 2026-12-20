//! What the templates print: an entry with its Markdown rendered and its times in the zone of the reader.

use kera_template::Html;

use crate::clock::{Instant, Zone};
use crate::store::Entry;

pub struct EntryView {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub html: Html,
    pub created_at: String,
    pub updated_at: String,
    /// Whether it was changed after it was written.
    pub edited: bool,
    pub can_edit: bool,
}

/// Markdown as HTML. The renderer escapes every piece of text and passes no raw HTML or script URL through, so its
/// output is markup that a template may print as it is.
pub fn markdown(source: &str) -> Html {
    Html::trusted(til_markdown::render(source))
}

/// A stored time as `2006-01-02 15:04`; one that can't be read is shown as it is stored.
fn shown(stored: &str, parsed: Option<&Instant>, zone: &Zone) -> String {
    match parsed {
        Some(instant) => zone.minute_of(instant),
        None => stored.to_string(),
    }
}

impl EntryView {
    pub fn new(entry: &Entry, can_edit: bool, zone: &Zone) -> EntryView {
        let created = Instant::parse(&entry.created_at);
        let updated = Instant::parse(&entry.updated_at);
        let edited = match (&created, &updated) {
            (Some(created), Some(updated)) => updated.is_well_after(created),
            _ => false,
        };
        EntryView {
            id: entry.id,
            title: entry.title.clone(),
            body: entry.body.clone(),
            html: markdown(&entry.body),
            created_at: shown(&entry.created_at, created.as_ref(), zone),
            updated_at: shown(&entry.updated_at, updated.as_ref(), zone),
            edited,
            can_edit,
        }
    }
}
