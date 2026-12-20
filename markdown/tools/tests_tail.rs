
/// How many times `needle` is in `hay`.
fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

/// Whether `html` holds a tag or an attribute that could run a script.
fn has_script(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("<script")
        || lower.contains("<iframe")
        || lower.contains("<svg")
        || lower.contains("<img src=x")
        || lower.contains("href=\"javascript")
        || lower.contains("src=\"javascript")
        || lower.contains("href=\"vbscript")
        || lower.contains("href=\"data")
        || lower.contains("src=\"data")
        || lower.contains(" onerror=\"")
        || lower.contains(" onload=\"")
        || lower.contains(" onclick=\"")
}

/// Here this renderer differs from goldmark, which nests as deep as its input: a marker beyond the limit is text.
#[test]
fn nested_quotes_stop_at_the_limit() {
    let html = render(&format!("{} x\n", ">".repeat(10_000)));
    assert_eq!(count(&html, "<blockquote>"), 64);
    assert_eq!(count(&html, "</blockquote>"), 64);
    assert!(html.contains("&gt;&gt;"));
    let spaced = render(&format!("{}x\n", "> ".repeat(10_000)));
    assert_eq!(count(&spaced, "<blockquote>"), 64);
}

/// The same limit holds for lists, where a list and its item are two levels.
#[test]
fn nested_lists_stop_at_the_limit() {
    let html = render(&format!("{}x\n", "- ".repeat(10_000)));
    assert_eq!(count(&html, "<ul>"), 32);
    assert_eq!(count(&html, "</ul>"), 32);
    assert_eq!(count(&html, "<li>"), 32);
    let mixed = render(&format!("{}x\n", "> - ".repeat(5_000)));
    assert_eq!(count(&mixed, "<blockquote>") + count(&mixed, "<ul>") + count(&mixed, "<li>"), 64);
}

/// Two more places where this renderer and the Go pipeline part ways.
#[test]
fn other_differences() {
    // goldmark takes a destination with any number of nested parentheses, in time that can grow with the square
    // of a line's length. Here 32 levels are the limit, as in cmark.
    let nested = |depth: usize| format!("[a](/u{}{})\n", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(render(&nested(32)), format!("<p><a href=\"/u{}{}\" rel=\"nofollow\">a</a></p>\n", "(".repeat(32), ")".repeat(32)));
    assert_eq!(render(&nested(33)), format!("<p>[a](/u{}{})</p>\n", "(".repeat(33), ")".repeat(33)));
    // bluemonday leaves a stray `</a>` where a link that it drops holds an image that it drops too.
    check("[![a:b](javascript:x)](javascript:y) c", "<p> c</p>\n");
}

/// A page is no larger than a few times its source, where goldmark's grows with the square of it.
#[test]
fn amplification_is_bounded() {
    // A wide header and many short rows.
    let source = format!("|{}\n|{}\n{}", "a|".repeat(3_000), "-|".repeat(3_000), "a\n".repeat(10_000));
    let html = render(&source);
    assert_eq!(count(&html, "<tr>"), 10_001);
    assert_eq!(count(&html, "<td>a</td>"), 10_000);
    assert_eq!(count(&html, "<td></td>"), 65_536);
    // A long definition and many links to it.
    let source = format!("[a]: /{}\n\n{}", "x".repeat(25_000), "[a] ".repeat(8_000));
    let html = render(&source);
    assert_eq!(count(&html, "<a href="), 3);
    assert_eq!(count(&html, "[a]"), 7_997);
    // A source that is longer than the limit may take as much as its own length.
    let source = format!("[a]: /{}\n\n{}", "x".repeat(999), "[a] ".repeat(50_000));
    assert_eq!(count(&render(&source), "<a href="), 201);
}

/// Brackets that open no link are text, however many there are, as in goldmark.
#[test]
fn nested_brackets() {
    let open = "[".repeat(10_000);
    let close = "]".repeat(10_000);
    assert_eq!(render(&format!("{}a{}\n", open, close)), format!("<p>{}a{}</p>\n", open, close));
    assert_eq!(render(&open), format!("<p>{}</p>\n", open));
    assert_eq!(render(&close), format!("<p>{}</p>\n", close));
    let html = render(&format!("{}[a](/u){}\n", "[".repeat(400), "]".repeat(400)));
    assert_eq!(count(&html, "<a href=\"/u\" rel=\"nofollow\">a</a>"), 1);
    assert_eq!(count(&html, "<a "), 1);
    // A label that starts more than 998 bytes after the first open one is no link, in goldmark too.
    let html = render(&format!("{}[a](/u){}\n", "[".repeat(5_000), close));
    assert_eq!(count(&html, "<a "), 0);
    let images = render(&format!("{}a{}\n", "![".repeat(2_000), "](/u)".repeat(2_000)));
    assert_eq!(count(&images, "<img "), 1);
}

/// Emphasis nests as deep as its input, in a tree that no function walks by recursion.
#[test]
fn nested_emphasis() {
    let html = render(&format!("{}a{}\n", "*".repeat(9_999), "*".repeat(9_999)));
    assert_eq!(count(&html, "<strong>"), 4_999);
    assert_eq!(count(&html, "<em>"), 1);
    let html = render(&format!("{}a{}\n", "*_".repeat(5_000), "_*".repeat(5_000)));
    assert_eq!(count(&html, "<em>"), 6_667);
    assert_eq!(count(&html, "</em>"), 6_667);
}

/// Input on which a renderer that looks ahead from every marker takes time that grows with the square of its
/// length. These return at once.
#[test]
fn long_runs() {
    for unit in [
        "a_", "*a ", "a* ", "*a **a ", "~~a ", "`a ", "[a](<b ", "[a](b", "[a](b \"", "<!-- ", "<? ", "<!A ",
        "<![CDATA[ ", "<a ", "<a b=\"", "<http://a", "&", "\\", "www.", "http://", "a@", "[a]", "](", "|", "\t",
        "> ", "- ", "1. ", "#", "\n", "\r", "\u{0}", "- a\n\n", "[a]: /u\n", "| a |\n",
    ] {
        let html = render(&unit.repeat(30_000));
        assert!(!has_script(&html));
    }
    assert!(render(&format!("{}x\n{}", "- ".repeat(30), "\n".repeat(100_000))).starts_with("<ul>"));
    assert!(render(&format!("{}{}", "[a]: /u\n".repeat(20_000), "[a] ".repeat(20_000))).starts_with("<p><a href="));
    assert!(render(&format!("http://a.b/{}", "(".repeat(100_000))).starts_with("<p><a href="));
}

/// What is known to get a script past a careless renderer or sanitizer gets none past this one.
#[test]
fn no_script_survives() {
    for source in [
        "<script>alert(1)</script>",
        "<ScRiPt src=//x.y></ScRiPt>",
        "a <script>alert(1)</script> b",
        "<img src=x onerror=alert(1)>",
        "<svg/onload=alert(1)>",
        "<iframe src=\"javascript:alert(1)\"></iframe>",
        "<a href=\"javascript:alert(1)\">x</a>",
        "<div onclick=\"alert(1)\">x</div>",
        "[x](javascript:alert(1))",
        "[x](JaVaScRiPt:alert(1))",
        "[x](javascript&colon;alert(1))",
        "[x](&#106;avascript:alert(1))",
        "[x](&#x6A;avascript:alert(1))",
        "[x](java\u{0}script:alert(1))",
        "[x](<javascript:alert(1)>)",
        "[x](\\javascript:alert(1))",
        "[x]( javascript:alert(1))",
        "[x](vbscript:msgbox(1))",
        "[x](data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==)",
        "[x](data:text/html,<script>alert(1)</script>)",
        "![x](javascript:alert(1))",
        "![x](data:image/svg+xml,<svg/onload=alert(1)>)",
        "<javascript:alert(1)>",
        "[x]: javascript:alert(1)\n\n[x]",
        "[x]: data:text/html,x\n\n![x]",
        "[x](/u \"t\\\" onclick=\\\"alert(1)\")",
        "[x](/u 't\" onmouseover=\"alert(1)')",
        "![a\" onerror=\"alert(1)](/i.png)",
        "![a](/i.png \"t\\\" onerror=\\\"alert(1)\")",
        "```\"><script>alert(1)</script>\nx\n```",
        "``` x\" onclick=\"alert(1)\nx\n```",
        "`</code><script>alert(1)</script>`",
        "    </code></pre><script>alert(1)</script>",
        "| <script>alert(1)</script> |\n|---|\n| <img src=x onerror=alert(1)> |",
        "# <script>alert(1)</script>",
        "> <script>alert(1)</script>",
        "- <script>alert(1)</script>",
        "&lt;script&gt;alert(1)&lt;/script&gt;",
        "&#60;script&#62;alert(1)&#60;/script&#62;",
        "\\<script\\>alert(1)\\</script\\>",
        "<<script>script>alert(1)<</script>/script>",
        "<!--<script>alert(1)</script>-->",
        "<![CDATA[<script>alert(1)</script>]]>",
        "http://a.b/\"onmouseover=\"alert(1)",
        "www.a.b/'onmouseover='alert(1)",
        "<http://a.b/\"onmouseover=\"alert(1)>",
        "a@b.co\"onmouseover=\"alert(1)",
        "[x](http://a.b/\"onmouseover=\"alert(1))",
        "[x](http://a.b/ \"t\")<script>",
        "</p><script>alert(1)</script><p>",
        "<p><script>alert(1)</script></p>",
        "x\n<script>alert(1)</script>\ny",
    ] {
        let html = render(source);
        assert!(!has_script(&html), "{}", html);
        // Every tag that is written is one of the renderer's own.
        for tag in html.split('<').skip(1) {
            let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect();
            let known = [
                "p", "/p", "br", "a", "/a", "em", "/em", "strong", "/strong", "del", "/del", "code", "/code", "pre",
                "/pre", "img", "ul", "/ul", "ol", "/ol", "li", "/li", "blockquote", "/blockquote", "h1", "/h1", "h2",
                "/h2", "h3", "/h3", "h4", "/h4", "h5", "/h5", "h6", "/h6", "hr", "table", "/table", "thead", "/thead",
                "tbody", "/tbody", "tr", "/tr", "th", "/th", "td", "/td", "input",
            ];
            assert!(known.contains(&name.as_str()), "{}", html);
        }
    }
}

/// A document cut off at any character, or started at any, is rendered without a panic.
#[test]
fn every_prefix_and_suffix() {
    let source = "# 제목 *강조*\n\n한글 문단 **굵게** ~~취소~~ `코드` [링크](https://예시.한국/경로 \"제목\") ![그림](/i.png)\n\
                  <b>raw</b> <!-- c --> &amp; &#x41; \\* www.a.b a@b.co <http://a.b>\n\n\
                  - [ ] 할 일\n  - 중첩\n\n    문단\n1. 하나\n2) 둘\n\n> 인용\n> ```go\n> x := 1\n> ```\n\n\
                  | 가 | 나 |\n|:--|--:|\n| `a\\|b` | [r] |\n\n    code\n\n---\n\n[r]: </u v> 'title'\n\nsetext\n===\n<div>\nx\n</div>\n";
    for (at, _) in source.char_indices() {
        if let Some(prefix) = source.get(..at) {
            assert!(!has_script(&render(prefix)));
        }
        if let Some(suffix) = source.get(at..) {
            assert!(!has_script(&render(suffix)));
        }
    }
}

/// Random text made of the characters that mean something in Markdown is rendered without a panic, into HTML
/// whose tags are closed in the order in which they were opened.
#[test]
fn random_text() {
    let pieces = [
        "*", "_", "~", "`", "[", "]", "(", ")", "!", "<", ">", "\\", "|", "#", "-", "+", "=", ":", "\"", "'", "&", ";",
        "/", " ", "  ", "\t", "\n", "\n\n", "\r\n", "> ", "- ", "1. ", "    ", "```", "](", "][", "]: ", "<a ", "</",
        "-->", "<!--", "한", "é", "\u{a0}", "\u{0}", "http://a.b/", "www.a.b", "a@b.c", "%", "&amp;", "&#", "a", "b",
        "0", "x", "<script>", "javascript:", "\"onclick=\"",
    ];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut round = 0;
    while round < 3_000 {
        let mut source = String::new();
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let length = (seed >> 33) % 40;
        let mut i = 0;
        while i < length {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let pick = ((seed >> 33) % pieces.len() as u64) as usize;
            if let Some(piece) = pieces.get(pick) {
                source.push_str(piece);
            }
            i += 1;
        }
        let html = render(&source);
        assert!(!has_script(&html), "{:?}", source);
        assert!(is_balanced(&html), "{:?} gave {:?}", source, html);
        round += 1;
    }
}

/// Whether every tag that `html` opens is closed, innermost first.
fn is_balanced(html: &str) -> bool {
    let mut open: Vec<String> = Vec::new();
    for tag in html.split('<').skip(1) {
        let closing = tag.starts_with('/');
        let name: String = tag.chars().skip(if closing { 1 } else { 0 }).take_while(|c| c.is_ascii_alphanumeric()).collect();
        if name == "br" || name == "hr" || name == "img" || name == "input" {
            continue;
        }
        if closing {
            if open.pop() != Some(name) {
                return false;
            }
        } else {
            open.push(name);
        }
    }
    open.is_empty()
}
