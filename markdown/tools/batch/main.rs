use std::io::Read;
use std::io::Write;

// Renders each record of stdin, where a record ends at the byte 0x1e, and writes each result with 0x1e after it.
fn main() {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let mut out: Vec<u8> = Vec::new();
    for record in input.split(|&c| c == 0x1e) {
        let text = match std::str::from_utf8(record) {
            Ok(text) => text,
            Err(_) => "",
        };
        out.extend_from_slice(til_markdown::render(text).as_bytes());
        out.push(0x1e);
    }
    let _ = std::io::stdout().write_all(&out);
}
