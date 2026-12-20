//! What `render` writes, against what goldmark 1.8.5 with bluemonday 1.0.27 wrote for the same input: the expected
//! strings below are that pipeline's output, but for the tests at the end, which say so.

use super::render;

fn check(source: &str, expected: &str) {
    assert_eq!(render(source), expected);
}

/// The entries of the site as they were when this was written.
#[test]
fn site_entries() {
    check("* https://blog.benelog.net/call-by-value\n\nGo 언어의 경우도 추가", "<ul>\n<li><a href=\"https://blog.benelog.net/call-by-value\" rel=\"nofollow\">https://blog.benelog.net/call-by-value</a></li>\n</ul>\n<p>Go 언어의 경우도 추가</p>\n");
    check("hidden class는 [JEP 371: Hidden Classes](https://openjdk.org/jeps/371)로 JDK 15에 추가된 특수한 클래스입니다. `Lookup.defineHiddenClass()` 메서드로 정의하며, 클래스 이름으로 찾을 수 없고 참조가 사라지면 개별적으로 언로드될 수 있어서, 프레임워크나 JDK가 실행 시점에 만들어 내는 코드에 적합합니다.", "<p>hidden class는 <a href=\"https://openjdk.org/jeps/371\" rel=\"nofollow\">JEP 371: Hidden Classes</a>로 JDK 15에 추가된 특수한 클래스입니다. <code>Lookup.defineHiddenClass()</code> 메서드로 정의하며, 클래스 이름으로 찾을 수 없고 참조가 사라지면 개별적으로 언로드될 수 있어서, 프레임워크나 JDK가 실행 시점에 만들어 내는 코드에 적합합니다.</p>\n");
    check("https://blog.benelog.net/github-actions-tuning\n\non 절로 이동하기가 튜닝의 핵심", "<p><a href=\"https://blog.benelog.net/github-actions-tuning\" rel=\"nofollow\">https://blog.benelog.net/github-actions-tuning</a></p>\n<p>on 절로 이동하기가 튜닝의 핵심</p>\n");
    check("https://blog.benelog.net/floating-point-big-decimal\n\n* IEEE 754 설명 보강\n* 1991년 걸프전 패트리어트 미사일 요격 실패 사례 추가\n* Java Money (JSR 354) 예제 보강", "<p><a href=\"https://blog.benelog.net/floating-point-big-decimal\" rel=\"nofollow\">https://blog.benelog.net/floating-point-big-decimal</a></p>\n<ul>\n<li>IEEE 754 설명 보강</li>\n<li>1991년 걸프전 패트리어트 미사일 요격 실패 사례 추가</li>\n<li>Java Money (JSR 354) 예제 보강</li>\n</ul>\n");
    check("https://blog.benelog.net/vo-vs-dto", "<p><a href=\"https://blog.benelog.net/vo-vs-dto\" rel=\"nofollow\">https://blog.benelog.net/vo-vs-dto</a></p>\n");
    check("https://blog.benelog.net/java-auto-boxing", "<p><a href=\"https://blog.benelog.net/java-auto-boxing\" rel=\"nofollow\">https://blog.benelog.net/java-auto-boxing</a></p>\n");
    check("https://errorprone.info/index", "<p><a href=\"https://errorprone.info/index\" rel=\"nofollow\">https://errorprone.info/index</a></p>\n");
    check("https://blog.benelog.net/thread-safety-annotations", "<p><a href=\"https://blog.benelog.net/thread-safety-annotations\" rel=\"nofollow\">https://blog.benelog.net/thread-safety-annotations</a></p>\n");
    check("https://blog.benelog.net/java-external-process", "<p><a href=\"https://blog.benelog.net/java-external-process\" rel=\"nofollow\">https://blog.benelog.net/java-external-process</a></p>\n");
    check("* C++에서는 int&과 같이 표현\n* C#에는 ref로 명시한다.\n* Ada는 allias 키워드 존재. allias 없으면 반환할 때 복사함.", "<ul>\n<li>C++에서는 int&amp;과 같이 표현</li>\n<li>C#에는 ref로 명시한다.</li>\n<li>Ada는 allias 키워드 존재. allias 없으면 반환할 때 복사함.</li>\n</ul>\n");
    check("Copy trait 등", "<p>Copy trait 등</p>\n");
    check("three.js, babylon.js, Godot 등의 차이점", "<p>three.js, babylon.js, Godot 등의 차이점</p>\n");
    check("asdfsf", "<p>asdfsf</p>\n");
    check("* 설명 : https://blog.benelog.net/dolthub-app\n* https://chain.benelog.net", "<ul>\n<li>설명 : <a href=\"https://blog.benelog.net/dolthub-app\" rel=\"nofollow\">https://blog.benelog.net/dolthub-app</a></li>\n<li><a href=\"https://chain.benelog.net\" rel=\"nofollow\">https://chain.benelog.net</a></li>\n</ul>\n");
    check("* 설명: https://blog.benelog.net/cloud-run-turso-app\n   * 중간에 Back4app은 시행 착오\n* 결과물 https://til.benelog.net/", "<ul>\n<li>설명: <a href=\"https://blog.benelog.net/cloud-run-turso-app\" rel=\"nofollow\">https://blog.benelog.net/cloud-run-turso-app</a>\n<ul>\n<li>중간에 Back4app은 시행 착오</li>\n</ul>\n</li>\n<li>결과물 <a href=\"https://til.benelog.net/\" rel=\"nofollow\">https://til.benelog.net/</a></li>\n</ul>\n");
    check("https://blog.benelog.net/claude-code-steering", "<p><a href=\"https://blog.benelog.net/claude-code-steering\" rel=\"nofollow\">https://blog.benelog.net/claude-code-steering</a></p>\n");
    check("* https://blog.benelog.net/java-string-concat", "<ul>\n<li><a href=\"https://blog.benelog.net/java-string-concat\" rel=\"nofollow\">https://blog.benelog.net/java-string-concat</a></li>\n</ul>\n");
}

/// Every line of a paragraph ends in a `<br>`, and two spaces or a backslash change nothing but the spaces.
#[test]
fn paragraphs_and_breaks() {
    check("hello", "<p>hello</p>\n");
    check("one\ntwo\nthree\n", "<p>one<br>\ntwo<br>\nthree</p>\n");
    check("a  \nb\\\nc \nd\n\ne\n", "<p>a<br>\nb<br>\nc<br>\nd</p>\n<p>e</p>\n");
    check("a\\\n", "<p>a\\</p>\n");
    check("  indented\n   more\n", "<p>indented<br>\nmore</p>\n");
    check("a\n\n\n\nb", "<p>a</p>\n<p>b</p>\n");
    check("last\\", "<p>last\\</p>\n");
    check("trailing  ", "<p>trailing</p>\n");
}

/// ATX and setext headings.
#[test]
fn headings() {
    check("# h1\n## h2 ##\n### h3 ###   \n#### h4 # #\n##### h5 #x\n###### h6\n####### h7\n#no\n#\n# \n", "<h1>h1</h1>\n<h2>h2</h2>\n<h3>h3</h3>\n<h4>h4 #</h4>\n<h5>h5 #x</h5>\n<h6>h6</h6>\n<p>####### h7<br>\n#no</p>\n<h1></h1>\n<h1></h1>\n");
    check("Title\n=====\n\nSub\ntitle\n---\n", "<h1>Title</h1>\n<h2>Sub<br>\ntitle</h2>\n");
    check("# *e* `c` [l](/u)\n", "<h1><em>e</em> <code>c</code> <a href=\"/u\" rel=\"nofollow\">l</a></h1>\n");
    check("===\n\n---\n\na\n    ---\n", "<p>===</p>\n<hr>\n<p>a<br>\n---</p>\n");
    check("  # ind\n    # code\n", "<h1>ind</h1>\n<pre><code># code\n</code></pre>\n");
}

/// Emphasis, strong emphasis and their edge cases.
#[test]
fn emphasis() {
    check("*a* **b** ***c*** _a_ __b__ ___c___\n", "<p><em>a</em> <strong>b</strong> <em><strong>c</strong></em> <em>a</em> <strong>b</strong> <em><strong>c</strong></em></p>\n");
    check("a*b*c a_b_c a__b__c snake_case_word\n", "<p>a<em>b</em>c a_b_c a__b__c snake_case_word</p>\n");
    check("*a **b** c* **a *b* c**\n", "<p><em>a <strong>b</strong> c</em> <strong>a <em>b</em> c</strong></p>\n");
    check("* a *\n\n** a **\n\n*a *b\n", "<ul>\n<li>a *</li>\n</ul>\n<p>** a **</p>\n<p>*a *b</p>\n");
    check("***a* b** ***a** b*\n", "<p><strong><em>a</em> b</strong> <em><strong>a</strong> b</em></p>\n");
    check("**한글**은 **한글**. *가*나\n", "<p><strong>한글</strong>은 <strong>한글</strong>. <em>가</em>나</p>\n");
    check("*a\nb*\n", "<p><em>a<br>\nb</em></p>\n");
    check("*(a)*b _(a)_b a*\"b\"*c\n", "<p>*(a)<em>b _(a)_b a</em>&#34;b&#34;*c</p>\n");
    check("\\*a\\* \\_b\\_\n", "<p>*a* _b_</p>\n");
    check("****a**** *a**b**c* __a_ b_\n", "<p><strong><strong>a</strong></strong> <em>a<strong>b</strong>c</em> <em><em>a</em> b</em></p>\n");
}

/// GFM strikethrough, with one tilde or two.
#[test]
fn strikethrough() {
    check("~~a~~ ~b~ ~~~c~~~ ~~a~ ~a~~ a~~b~~c\n", "<p><del>a</del> <del>b</del> ~~~c~~~ <del><del>a</del> <del>a</del></del> a<del>b</del>c</p>\n");
    check("~~*a*~~ *~~a~~*\n", "<p><del><em>a</em></del> <em><del>a</del></em></p>\n");
    check("~~a\n\nb~~\n", "<p>~~a</p>\n<p>b~~</p>\n");
}

/// Code spans.
#[test]
fn code_spans() {
    check("`a` ``b`c`` ` d ` `  e  ` ` `\n", "<p><code>a</code> <code>b`c</code> <code>d</code> <code> e </code> <code> </code></p>\n");
    check("`<&\"'>` `a\\`\n", "<p><code>&lt;&amp;&#34;&#39;&gt;</code> <code>a\\</code></p>\n");
    check("`unclosed ``two` ```three``\n", "<p><code>unclosed ``two</code> ```three``</p>\n");
    check("`a\nb` `a  \nb`\n", "<p><code>a b</code> <code>a   b</code></p>\n");
    check("`한글 코드`\n", "<p><code>한글 코드</code></p>\n");
}

/// Fenced and indented code blocks, and what becomes of the info string.
#[test]
fn code_blocks() {
    check("```\ncode <b>\n```\n", "<pre><code>code &lt;b&gt;\n</code></pre>\n");
    check("```go\nfmt.Println(\"x\")\n```\n", "<pre><code class=\"language-go\">fmt.Println(&#34;x&#34;)\n</code></pre>\n");
    check("```c++\nx\n```\n", "<pre><code>x\n</code></pre>\n");
    check("```go lang\ny\n```\n", "<pre><code class=\"language-go\">y\n</code></pre>\n");
    check("~~~ a`b &amp;x\n<z>\n~~~\n", "<pre><code>&lt;z&gt;\n</code></pre>\n");
    check("``` 한글\nx\n```\n", "<pre><code class=\"language-한글\">x\n</code></pre>\n");
    check("```\nunterminated\n\n  x\n", "<pre><code>unterminated\n\n  x\n</code></pre>\n");
    check("````\n```\nx\n```\n````\n", "<pre><code>```\nx\n```\n</code></pre>\n");
    check("    code\n\tcode\n\n  \tmixed\n", "<pre><code>code\ncode\n\nmixed\n</code></pre>\n");
    check("    a\n\n\n    b\n\n\nx\n    lazy\n", "<pre><code>a\n\n\nb\n</code></pre>\n<p>x<br>\nlazy</p>\n");
    check("   ```\n   a\n  b\n    c\n   ```\n", "<pre><code>a\nb\n c\n</code></pre>\n");
    check("> ```\n> a\nb\n", "<blockquote>\n<pre><code>a\n</code></pre>\n</blockquote>\n<p>b</p>\n");
}

/// Bullet and ordered lists, tight and loose, nested, and where one may start.
#[test]
fn lists() {
    check("- a\n- b\n\n* c\n+ d\n", "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n<ul>\n<li>d</li>\n</ul>\n");
    check("1. x\n2. y\n3) z\n", "<ol>\n<li>x</li>\n<li>y</li>\n</ol>\n<ol>\n<li>z</li>\n</ol>\n");
    check("3. a\n4. b\n", "<ol>\n<li>a</li>\n<li>b</li>\n</ol>\n");
    check("- a\n\n- b\n", "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n");
    check("- a\n  - b\n    - c\n\n  back\n", "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b\n<ul>\n<li>c</li>\n</ul>\n</li>\n</ul>\n<p>back</p>\n</li>\n</ul>\n");
    check("* 설명: https://blog.benelog.net/x\n   * 중간에 시행 착오\n* 결과물 https://til.benelog.net/\n", "<ul>\n<li>설명: <a href=\"https://blog.benelog.net/x\" rel=\"nofollow\">https://blog.benelog.net/x</a>\n<ul>\n<li>중간에 시행 착오</li>\n</ul>\n</li>\n<li>결과물 <a href=\"https://til.benelog.net/\" rel=\"nofollow\">https://til.benelog.net/</a></li>\n</ul>\n");
    check("1. a\n\n   b\n\n       code\n2. c\n   > q\n", "<ol>\n<li>\n<p>a</p>\n<p>b</p>\n<pre><code>code\n</code></pre>\n</li>\n<li>\n<p>c</p>\n<blockquote>\n<p>q</p>\n</blockquote>\n</li>\n</ol>\n");
    check("a\n- b\nc\n1. d\ne\n2. f\n", "<p>a</p>\n<ul>\n<li>b<br>\nc</li>\n</ul>\n<ol>\n<li>d<br>\ne</li>\n<li>f</li>\n</ol>\n");
    check("- a\n-\n- c\n\n-\n\n  y\n", "<ul>\n<li>\n<p>a</p>\n</li>\n<li></li>\n<li>\n<p>c</p>\n</li>\n<li></li>\n</ul>\n<p>y</p>\n");
    check("-no\n\n1.no\n\n1234567890. no\n", "<p>-no</p>\n<p>1.no</p>\n<p>1234567890. no</p>\n");
    check("- - - e\n\n- * + f\n\n- # h\n", "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li>e</li>\n</ul>\n</li>\n</ul>\n</li>\n<li>\n<ul>\n<li>\n<ul>\n<li>f</li>\n</ul>\n</li>\n</ul>\n</li>\n<li>\n<h1>h</h1>\n</li>\n</ul>\n");
    check("-\ta\n\n1.\tb\n", "<ul>\n<li>a</li>\n</ul>\n<ol>\n<li>b</li>\n</ol>\n");
    check("1234. foo\n    bar\n", "<ol>\n<li>foo<br>\nbar</li>\n</ol>\n");
    check("- a\n > q\n\n- b\n  ===\n", "<ul>\n<li>a</li>\n</ul>\n<blockquote>\n<p>q</p>\n</blockquote>\n<ul>\n<li>\n<h1>b</h1>\n</li>\n</ul>\n");
}

/// GFM task lists.
#[test]
fn task_lists() {
    check("- [ ] a\n- [x] b\n- [X] c\n", "<ul>\n<li><input disabled=\"\" type=\"checkbox\"> a</li>\n<li><input checked=\"\" disabled=\"\" type=\"checkbox\"> b</li>\n<li><input checked=\"\" disabled=\"\" type=\"checkbox\"> c</li>\n</ul>\n");
    check("1. [ ] o\n", "<ol>\n<li><input disabled=\"\" type=\"checkbox\"> o</li>\n</ol>\n");
    check("- [  ] no\n- [x]no\n- [ ]\n", "<ul>\n<li>[  ] no</li>\n<li><input checked=\"\" disabled=\"\" type=\"checkbox\"> no</li>\n<li><input disabled=\"\" type=\"checkbox\"> </li>\n</ul>\n");
    check("- a\n  [ ] not first\n", "<ul>\n<li>a<br>\n[ ] not first</li>\n</ul>\n");
    check("* [ ] *e*\n\n* [x] loose\n", "<ul>\n<li>\n<p><input disabled=\"\" type=\"checkbox\"> <em>e</em></p>\n</li>\n<li>\n<p><input checked=\"\" disabled=\"\" type=\"checkbox\"> loose</p>\n</li>\n</ul>\n");
    check("[ ] not in a list\n", "<p>[ ] not in a list</p>\n");
}

/// Block quotes, with lazy lines and things inside.
#[test]
fn blockquotes() {
    check("> a\nb\n> c\n\n> d\n>\n> e\n", "<blockquote>\n<p>a<br>\nb<br>\nc</p>\n</blockquote>\n<blockquote>\n<p>d</p>\n<p>e</p>\n</blockquote>\n");
    check(">f\n>>g\n> > > h\n", "<blockquote>\n<p>f</p>\n<blockquote>\n<p>g</p>\n<blockquote>\n<p>h</p>\n</blockquote>\n</blockquote>\n</blockquote>\n");
    check("> # h\n> - l\n> - m\n", "<blockquote>\n<h1>h</h1>\n<ul>\n<li>l</li>\n<li>m</li>\n</ul>\n</blockquote>\n");
    check(">\n", "<blockquote>\n</blockquote>\n");
    check("   > three\n    > four\n", "<blockquote>\n<p>three<br>\n&gt; four</p>\n</blockquote>\n");
    check("> a\n---\n", "<blockquote>\n<p>a</p>\n</blockquote>\n<hr>\n");
}

/// Thematic breaks.
#[test]
fn thematic_breaks() {
    check("***\n---\n___\n * * *\n- - -\n", "<hr>\n<hr>\n<hr>\n<hr>\n<hr>\n");
    check("**\n--\n-*-\n***a\n", "<h2>**</h2>\n<p>-*-<br>\n***a</p>\n");
}

/// GFM tables. The alignment of a column is not written.
#[test]
fn tables() {
    check("| a | b |\n|:--|--:|\n| 1 | 2 |\n| 3 |\n| 4 | 5 | 6 |\n", "<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>1</td>\n<td>2</td>\n</tr>\n<tr>\n<td>3</td>\n<td></td>\n</tr>\n<tr>\n<td>4</td>\n<td>5</td>\n</tr>\n</tbody>\n</table>\n");
    check("|a|\n|-|\n", "<table>\n<thead>\n<tr>\n<th>a</th>\n</tr>\n</thead>\n</table>\n");
    check("a|b\n-|-\n1|2\n", "<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>1</td>\n<td>2</td>\n</tr>\n</tbody>\n</table>\n");
    check("| a |\n| - | - |\n", "<table>\n<thead>\n<tr>\n<th>a</th>\n<th></th>\n</tr>\n</thead>\n</table>\n");
    check("text\n| a | b |\n|---|:-:|\n| `x\\|y` | \\| |\n| *e* | [l](/u) |\nafter\n", "<p>text</p>\n<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td><code>x|y</code></td>\n<td>|</td>\n</tr>\n<tr>\n<td><em>e</em></td>\n<td><a href=\"/u\" rel=\"nofollow\">l</a></td>\n</tr>\n<tr>\n<td>after</td>\n<td></td>\n</tr>\n</tbody>\n</table>\n");
    check("| a | b |\n|---|---|\n", "<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n</tr>\n</thead>\n</table>\n");
    check("| 가 | 나 |\n|---|---|\n| 다 | 라 |\n", "<table>\n<thead>\n<tr>\n<th>가</th>\n<th>나</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>다</td>\n<td>라</td>\n</tr>\n</tbody>\n</table>\n");
    check("- | a |\n  |---|\n  | 1 |\n", "<ul>\n<li>\n<table>\n<thead>\n<tr>\n<th>a</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>1</td>\n</tr>\n</tbody>\n</table>\n</li>\n</ul>\n");
    check("| a |\n|---|\n> q\n", "<table>\n<thead>\n<tr>\n<th>a</th>\n</tr>\n</thead>\n</table>\n<blockquote>\n<p>q</p>\n</blockquote>\n");
}

/// Links: inline, with titles, by reference, and what is no link.
#[test]
fn links() {
    check("[a](/u) [b](/u \"t\") [c](/u 't') [d](/u (t)) [e]( /u ) [f](</u v> \"t\")\n", "<p><a href=\"/u\" rel=\"nofollow\">a</a> <a href=\"/u\" title=\"t\" rel=\"nofollow\">b</a> <a href=\"/u\" title=\"t\" rel=\"nofollow\">c</a> <a href=\"/u\" title=\"t\" rel=\"nofollow\">d</a> <a href=\"/u\" rel=\"nofollow\">e</a> <a href=\"/u%20v\" title=\"t\" rel=\"nofollow\">f</a></p>\n");
    check("[JEP 371: Hidden Classes](https://openjdk.org/jeps/371)로 추가\n", "<p><a href=\"https://openjdk.org/jeps/371\" rel=\"nofollow\">JEP 371: Hidden Classes</a>로 추가</p>\n");
    check("[l][] [m] [n][o] [x]\n\n[l]: /l\n[m]: /m \"mt\"\n[O]: </o p> 'ot'\n", "<p><a href=\"/l\" rel=\"nofollow\">l</a> <a href=\"/m\" title=\"mt\" rel=\"nofollow\">m</a> <a href=\"/o%20p\" title=\"ot\" rel=\"nofollow\">n</a> [x]</p>\n");
    check("[a [b](/u) c](/v) [![i](/s)](/v) [*e* `c`](/u)\n", "<p>[a <a href=\"/u\" rel=\"nofollow\">b</a> c](/v) <a href=\"/v\" rel=\"nofollow\"><img src=\"/s\" alt=\"i\"></a> <a href=\"/u\" rel=\"nofollow\"><em>e</em> <code>c</code></a></p>\n");
    check("[a](/u \"plain title\") [b](/u \"a:b\") [c](/u \"한글 제목\") [d](/u \"it's\")\n", "<p><a href=\"/u\" title=\"plain title\" rel=\"nofollow\">a</a> <a href=\"/u\" rel=\"nofollow\">b</a> <a href=\"/u\" title=\"한글 제목\" rel=\"nofollow\">c</a> <a href=\"/u\" title=\"it&#39;s\" rel=\"nofollow\">d</a></p>\n");
    check("[a](#) [b]() [c](<>) [d](x#) [e](?)\n", "<p>a b c <a href=\"x\" rel=\"nofollow\">d</a> <a href=\"?\" rel=\"nofollow\">e</a></p>\n");
    check("[r1]: /u1\n[r2]:\n/u2\n[r3]: /u3 \"t3\"\n[r4]: /u4\n\"t4\"\n[r5]: /u5 \"t5\" x\n\n[r1] [r2] [r3] [r4] [r5]\n", "<p>[r5]: /u5 &#34;t5&#34; x</p>\n<p><a href=\"/u1\" rel=\"nofollow\">r1</a> <a href=\"/u2\" rel=\"nofollow\">r2</a> <a href=\"/u3\" title=\"t3\" rel=\"nofollow\">r3</a> <a href=\"/u4\" title=\"t4\" rel=\"nofollow\">r4</a> [r5]</p>\n");
    check("[x]: /1\n[x]: /2\n[X]: /3\n\n[x] [X] [ x ]\n", "<p><a href=\"/1\" rel=\"nofollow\">x</a> <a href=\"/1\" rel=\"nofollow\">X</a> <a href=\"/1\" rel=\"nofollow\"> x </a></p>\n");
    check("[ẞ]: /ss\n[ΑΓΩ]: /greek\n\n[SS] [ß] [αγω]\n", "<p><a href=\"/ss\" rel=\"nofollow\">SS</a> <a href=\"/ss\" rel=\"nofollow\">ß</a> <a href=\"/greek\" rel=\"nofollow\">αγω</a></p>\n");
    check("[a](/u)(v) [a]](/u) [[a]](/u) [a](/u))\n", "<p><a href=\"/u\" rel=\"nofollow\">a</a>(v) [a]](/u) <a href=\"/u\" rel=\"nofollow\">[a]</a> <a href=\"/u\" rel=\"nofollow\">a</a>)</p>\n");
    check("[a](b(c)) [a](b(c) [a](b\\)c) [a](<b)c>) [a](b c)\n", "<p><a href=\"b(c)\" rel=\"nofollow\">a</a> [a](b(c) <a href=\"b)c\" rel=\"nofollow\">a</a> <a href=\"b)c\" rel=\"nofollow\">a</a> [a](b c)</p>\n");
    check("[a](/u\n\"t\") [a](\n/u\n) [a\nb](/u)\n", "<p><a href=\"/u\" title=\"t\" rel=\"nofollow\">a</a> <a href=\"/u\" rel=\"nofollow\">a</a> <a href=\"/u\" rel=\"nofollow\">a<br>\nb</a></p>\n");
}

/// Only `http`, `https`, `mailto` and relative URLs are linked, written as Go writes them.
#[test]
fn urls() {
    check("[x](javascript:alert(1)) [y](JAVASCRIPT:alert(1)) [z](vbscript:x) [f](file:///etc/passwd) [d](data:text/html;base64,AAAA) [i](data:image/png;base64,AAAA)\n", "<p>x y z f d i</p>\n");
    check("[a](http://example.com) [b](HTTP://EXAMPLE.COM/Path?Q=1#Frag) [c](https://user:pw@host:8080/p) [d](mailto:me@example.com)\n", "<p><a href=\"http://example.com\" rel=\"nofollow\">a</a> <a href=\"http://EXAMPLE.COM/Path?Q=1#Frag\" rel=\"nofollow\">b</a> <a href=\"https://user:pw@host:8080/p\" rel=\"nofollow\">c</a> <a href=\"mailto:me@example.com\" rel=\"nofollow\">d</a></p>\n");
    check("[a](//example.com/x) [b](/abs) [c](rel/path) [d](../up) [e](?q=1) [f](#frag) [g](a:b) [h](a/b:c) [i](:x)\n", "<p><a href=\"//example.com/x\" rel=\"nofollow\">a</a> <a href=\"/abs\" rel=\"nofollow\">b</a> <a href=\"rel/path\" rel=\"nofollow\">c</a> <a href=\"../up\" rel=\"nofollow\">d</a> <a href=\"?q=1\" rel=\"nofollow\">e</a> <a href=\"#frag\" rel=\"nofollow\">f</a> g <a href=\"a/b:c\" rel=\"nofollow\">h</a> i</p>\n");
    check("[a](/한글/경로?쿼리=값#조각) [b](http://한글.com/) [c](/a b) [d](</a b>) [e](/a%20b) [f](/p%4g) [g](/p%)\n", "<p><a href=\"/%ED%95%9C%EA%B8%80/%EA%B2%BD%EB%A1%9C?%EC%BF%BC%EB%A6%AC=%EA%B0%92#%EC%A1%B0%EA%B0%81\" rel=\"nofollow\">a</a> <a href=\"http://%ED%95%9C%EA%B8%80.com/\" rel=\"nofollow\">b</a> [c](/a b) <a href=\"/a%20b\" rel=\"nofollow\">d</a> <a href=\"/a%20b\" rel=\"nofollow\">e</a> f <a href=\"/p%25\" rel=\"nofollow\">g</a></p>\n");
    check("[a](/p&amp;q) [b](/p&#x41;q) [c](/p&copy;q) [d](/p\\&amp;q) [e](/p\"q) [f](/p'q) [g](/p<q>)\n", "<p><a href=\"/p&amp;q\" rel=\"nofollow\">a</a> <a href=\"/pAq\" rel=\"nofollow\">b</a> <a href=\"/p%C2%A9q\" rel=\"nofollow\">c</a> <a href=\"/p&amp;q\" rel=\"nofollow\">d</a> <a href=\"/p%22q\" rel=\"nofollow\">e</a> <a href=\"/p&#39;q\" rel=\"nofollow\">f</a> <a href=\"/p%3Cq%3E\" rel=\"nofollow\">g</a></p>\n");
    check("[a](http://a.b:x/) [b](http://a.b:80:90/) [c](http://[::1]/) [d](http://a!b@host/) [e](http://h%C3%A9.com/) [f](http://ho%73t/)\n", "<p>a b c <a href=\"http://a%21b@host/\" rel=\"nofollow\">d</a> <a href=\"http://h%C3%A9.com/\" rel=\"nofollow\">e</a> f</p>\n");
    check("[a](http:) [b](http:/x) [c](http:///x) [d](ftp://x.y/z) [e](tel:+1234) [f](/x#a#b) [g](javascript&colon;alert(1)) [h](java\tscript:x)\n", "<p><a href=\"http:\" rel=\"nofollow\">a</a> <a href=\"http:/x\" rel=\"nofollow\">b</a> <a href=\"http:///x\" rel=\"nofollow\">c</a> d e <a href=\"/x#a%23b\" rel=\"nofollow\">f</a> g [h](java\tscript:x)</p>\n");
    check("[a](javascript:x \"only title\") [b](&#106;avascript:x) [c](\\javascript:x) [d]( javascript:x) [e](jav&#x09;ascript:x)\n", "<p><a title=\"only title\">a</a> b c d e</p>\n");
}

/// Images, whose `alt` is the plain text of what is inside.
#[test]
fn images() {
    check("![a](http://x/y.png) ![](x.png) ![a b](x.png \"t\") ![a *b* `c` [d](e)](x.png)\n", "<p><img src=\"http://x/y.png\" alt=\"a\"> <img src=\"x.png\" alt=\"\"> <img src=\"x.png\" alt=\"a b\" title=\"t\"> <img src=\"x.png\" alt=\"a b c d\"></p>\n");
    check("![x](javascript:y \"t\") ![a&amp;b](x.png) ![a\"b](x.png) ![한글](x.png) ![a:b](javascript:x)\n", "<p><img alt=\"x\" title=\"t\"> <img src=\"x.png\"> <img src=\"x.png\"> <img src=\"x.png\" alt=\"한글\"> </p>\n");
    check("![a\nb](x.png)\n", "<p><img src=\"x.png\"></p>\n");
    check("![a ![b](c) d](e) [![a](b)](c)\n", "<p><img src=\"e\" alt=\"a b d\"> <a href=\"c\" rel=\"nofollow\"><img src=\"b\" alt=\"a\"></a></p>\n");
    check("![r] ![r][] ![s][r]\n\n[r]: /i.png \"ti\"\n", "<p><img src=\"/i.png\" alt=\"r\" title=\"ti\"> <img src=\"/i.png\" alt=\"r\" title=\"ti\"> <img src=\"/i.png\" alt=\"s\" title=\"ti\"></p>\n");
}

/// Autolinks in angle brackets, and bare URLs and addresses.
#[test]
fn autolinks() {
    check("<http://a.b/c?d=e&f=g> <ftp://x.y> <a@b.co> <mailto:a@b.co> <javascript:alert(1)> <http://a b> <a@b>\n", "<p><a href=\"http://a.b/c?d=e&amp;f=g\" rel=\"nofollow\">http://a.b/c?d=e&amp;f=g</a> ftp://x.y <a href=\"mailto:a@b.co\" rel=\"nofollow\">a@b.co</a> <a href=\"mailto:a@b.co\" rel=\"nofollow\">mailto:a@b.co</a> javascript:alert(1) &lt;http://a b&gt; <a href=\"mailto:a@b\" rel=\"nofollow\">a@b</a></p>\n");
    check("https://blog.benelog.net/call-by-value\n", "<p><a href=\"https://blog.benelog.net/call-by-value\" rel=\"nofollow\">https://blog.benelog.net/call-by-value</a></p>\n");
    check("* https://chain.benelog.net\n* 설명 : https://blog.benelog.net/dolthub-app\n", "<ul>\n<li><a href=\"https://chain.benelog.net\" rel=\"nofollow\">https://chain.benelog.net</a></li>\n<li>설명 : <a href=\"https://blog.benelog.net/dolthub-app\" rel=\"nofollow\">https://blog.benelog.net/dolthub-app</a></li>\n</ul>\n");
    check("www.x.com www.x.com/a_b. http://x.y/z(1)). https://a.b/c?d=e&amp;f a@b.co, a.b@c.d.e.\n", "<p><a href=\"http://www.x.com\" rel=\"nofollow\">www.x.com</a> <a href=\"http://www.x.com/a_b\" rel=\"nofollow\">www.x.com/a_b</a>. <a href=\"http://x.y/z(1))\" rel=\"nofollow\">http://x.y/z(1))</a>. <a href=\"https://a.b/c?d=e&amp;amp;f\" rel=\"nofollow\">https://a.b/c?d=e&amp;amp;f</a> <a href=\"mailto:a@b.co\" rel=\"nofollow\">a@b.co</a>, <a href=\"mailto:a.b@c.d.e\" rel=\"nofollow\">a.b@c.d.e</a>.</p>\n");
    check("x@y.z- x@y.z_ a@b http://localhost:8080/ http://1.2.3.4/ http://A.B/ ftp://a.b/c\n", "<p>x@y.z- x@y.z_ a@b http://localhost:8080/ http://1.2.3.4/ http://A.B/ ftp://a.b/c</p>\n");
    check("(http://a.b/c) (www.a.b) ~http://a.b~ \"http://a.b\" http://a.b/c&copy; http://a.b/x;y; www.foo@bar.com\n", "<p>(<a href=\"http://a.b/c\" rel=\"nofollow\">http://a.b/c</a>) (<a href=\"http://www.a.b\" rel=\"nofollow\">www.a.b</a>) <del><a href=\"http://a.b\" rel=\"nofollow\">http://a.b</a></del> &#34;http://a.b&#34; <a href=\"http://a.b/c\" rel=\"nofollow\">http://a.b/c</a>© <a href=\"http://a.b/x;y;\" rel=\"nofollow\">http://a.b/x;y;</a> <a href=\"http://www.foo@bar.com\" rel=\"nofollow\">www.foo@bar.com</a></p>\n");
    check("한글http://a.b/c 한글 http://a.b/한글 http://a.b/c?!. http://a.b/c**\n", "<p>한글http://a.b/c 한글 <a href=\"http://a.b/\" rel=\"nofollow\">http://a.b/</a>한글 <a href=\"http://a.b/c\" rel=\"nofollow\">http://a.b/c</a>?!. <a href=\"http://a.b/c\" rel=\"nofollow\">http://a.b/c</a>**</p>\n");
    check("[x http://a.b y](/z) [http://a.b] http://a.b/<x>\n", "<p><a href=\"/z\" rel=\"nofollow\">x http://a.b y</a> [http://a.b] <a href=\"http://a.b/\" rel=\"nofollow\">http://a.b/</a></p>\n");
}

/// Raw HTML is left out, and so are the scripts that it may carry.
#[test]
fn raw_html() {
    check("<div>\nhi\n</div>\n\nx <b>y</b> z <i class=\"c\">w</i> <br/> <!-- c --> <?pi?> <!DOCTYPE x> <![CDATA[x]]>\n", "\n<p>x y z w     </p>\n");
    check("<script>\nalert(1)\n</script>\nafter\n", "\n\n<p>after</p>\n");
    check("<img src=x onerror=alert(1)>\n\nx <img src=x onerror=alert(1)> y\n\n<iframe src=\"javascript:1\">\n", "\n<p>x  y</p>\n\n");
    check("<pre>\nx\n\ny\n</pre>\n\n<style>a{}</style>\n\n<!-- c\n\nd -->\nok\n", "\n\n\n\n\n<p>ok</p>\n");
    check("< a> <1> <a b=> <a 'x'> a < b > c\n", "<p>&lt; a&gt; &lt;1&gt; &lt;a b=&gt; &lt;a &#39;x&#39;&gt; a &lt; b &gt; c</p>\n");
    check("a <!-- unclosed\nb <a href=\"x\nc\n", "<p>a &lt;!-- unclosed<br>\nb &lt;a href=&#34;x<br>\nc</p>\n");
    check("<custom-tag a=\"b\">\n*a*\n\n</custom-tag>\n\ntext\n<custom>\n", "\n\n<p>text<br>\n</p>\n");
    check("<svg onload=alert(1)>\n\n<a href=\"javascript:alert(1)\">x</a>\n\n<math><mi//xlink:href=\"data:x,<script>alert(1)</script>\">\n", "\n<p>x</p>\n<p>&lt;mi//xlink:href=&#34;data:x,alert(1)&#34;&gt;</p>\n");
    check("</textarea><script>alert(1)</script>\n", "<p>alert(1)</p>\n");
}

/// Backslash escapes and character references, and what is escaped on the way out.
#[test]
fn escapes_and_entities() {
    check("\"q\" it's &amp; &copy; &#39; &quot; < > & 'x' a<b a>b a&b\n", "<p>&#34;q&#34; it&#39;s &amp; © &#39; &#34; &lt; &gt; &amp; &#39;x&#39; ab a&amp;b</p>\n");
    check("\\*a\\* \\_ \\\\ \\a \\한 \\& \\&amp; &nosuch; &#65; &#x41; &#X41;\n", "<p>*a* _ \\ \\a \\한 &amp; &amp;amp; &amp;nosuch; A A A</p>\n");
    check("&#0; &#xD800; &#1114112; &#x110000; &#12345678; &#x1234567; &; &#; &#x; &amp &AMP;\n", "<p>\u{fffd} \u{fffd} \u{fffd} \u{fffd} &amp;#12345678; &amp;#x1234567; &amp;; &amp;#; &amp;#x; &amp;amp &amp;</p>\n");
    check("&lt;script&gt;alert(1)&lt;/script&gt; &#60;b&#62; \\<b\\>\n", "<p>&lt;script&gt;alert(1)&lt;/script&gt; &lt;b&gt; &lt;b&gt;</p>\n");
    check("\\", "<p>\\</p>\n");
    check("\\\n", "<p>\\</p>\n");
    check("a\\", "<p>a\\</p>\n");
    check("&", "<p>&amp;</p>\n");
    check("&#", "<p>&amp;#</p>\n");
    check("\\\\\\", "<p>\\\\</p>\n");
    check(" \\ ", "<p>\\</p>\n");
}

/// Text in other scripts, and characters that are white space or punctuation only in Unicode.
#[test]
fn unicode() {
    check("한글 문단입니다.\n두 번째 줄 **강조**와 `코드`, [링크](https://예시.한국/경로).\n", "<p>한글 문단입니다.<br>\n두 번째 줄 <strong>강조</strong>와 <code>코드</code>, <a href=\"https://%EC%98%88%EC%8B%9C.%ED%95%9C%EA%B5%AD/%EA%B2%BD%EB%A1%9C\" rel=\"nofollow\">링크</a>.</p>\n");
    check("\u{feff}bom\n\n\u{a0}nbsp\u{a0}\n\n*\u{a0}a\u{a0}*\n\n**a**\u{3000}**b**\n", "<p>\u{feff}bom</p>\n<p>\u{a0}nbsp\u{a0}</p>\n<p>*\u{a0}a\u{a0}*</p>\n<p><strong>a</strong>\u{3000}<strong>b</strong></p>\n");
    check("_a_—_b_ “*q*” «*r*» *€*a a*€*\n", "<p><em>a</em>—<em>b</em> “<em>q</em>” «<em>r</em>» <em>€<em>a a</em>€</em></p>\n");
    check("C++에서는 int&과 같이 표현\nC#에는 ref로 명시한다.\n", "<p>C++에서는 int&amp;과 같이 표현<br>\nC#에는 ref로 명시한다.</p>\n");
    check("😀 *😀* [😀](/😀 \"😀\")\n", "<p>😀 <em>😀</em> <a href=\"/%F0%9F%98%80\" rel=\"nofollow\">😀</a></p>\n");
}

/// Carriage returns, NUL, tabs and other control characters.
#[test]
fn line_endings_and_control() {
    check("a\r\nb\r\n\r\nc\r\n", "<p>a<br>\nb</p>\n<p>c</p>\n");
    check("a  \r\nb\\\r\nc\rd\n", "<p>a<br>\nb<br>\nc\nd</p>\n");
    check("- a\r\n- b\r\n\r\n```\r\nx\r\n```\r\n", "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n<pre><code>x\n</code></pre>\n");
    check("a\u{0}b `c\u{0}d`\n\n    e\u{0}f\n\n[g\u{0}](/h\u{0} \"i\u{0}\")\n", "<p>a\u{fffd}b <code>c\u{fffd}d</code></p>\n<pre><code>e\u{fffd}f\n</code></pre>\n<p><a href=\"/h%00\" rel=\"nofollow\">g\u{fffd}</a></p>\n");
    check("\u{0}", "<p>\u{fffd}</p>\n");
    check("tab\there\n\n\ttab code\n\n>\t\tq\n\n-\t\tc\n", "<p>tab\there</p>\n<pre><code>tab code\n</code></pre>\n<blockquote>\n<pre><code>  q\n</code></pre>\n</blockquote>\n<ul>\n<li>\n<pre><code>  c\n</code></pre>\n</li>\n</ul>\n");
    check("a\u{b}b\u{c}c\n\n\u{b}\n\n# h\u{b}\n", "<p>a\u{b}b\u{c}c</p>\n<p>\u{b}</p>\n<h1>h\u{b}</h1>\n");
    check("a\u{7f}b\u{1}c\u{1b}d\n", "<p>a\u{7f}b\u{1}c\u{1b}d</p>\n");
}

/// Input that ends where something is still open.
#[test]
fn unfinished() {
    check("", "");
    check("\n", "");
    check("   \n\t\n  \n", "");
    check("*", "<ul>\n<li></li>\n</ul>\n");
    check("_", "<p>_</p>\n");
    check("`", "<p>`</p>\n");
    check("[", "<p>[</p>\n");
    check("]", "<p>]</p>\n");
    check("![", "<p>![</p>\n");
    check("<", "<p>&lt;</p>\n");
    check(">", "<blockquote>\n</blockquote>\n");
    check("#", "<h1></h1>\n");
    check("-", "<ul>\n<li></li>\n</ul>\n");
    check("1.", "<ol>\n<li></li>\n</ol>\n");
    check("```", "<pre><code></code></pre>\n");
    check("~~~", "<pre><code></code></pre>\n");
    check("|", "<p>|</p>\n");
    check("|-|", "<p>|-|</p>\n");
    check("x\n===", "<h1>x</h1>\n");
    check("- ", "<ul>\n<li></li>\n</ul>\n");
    check("> ", "<blockquote>\n</blockquote>\n");
    check("[a](", "<p>[a](</p>\n");
    check("[a](b", "<p>[a](b</p>\n");
    check("[a](b \"c", "<p>[a](b &#34;c</p>\n");
    check("[a][", "<p>[a][</p>\n");
    check("[a]:", "<p>[a]:</p>\n");
    check("[a]: b \"c", "<p>[a]: b &#34;c</p>\n");
    check("<a", "<p>&lt;a</p>\n");
    check("<a b=\"c", "<p>&lt;a b=&#34;c</p>\n");
    check("<!--", "\n");
    check("<?", "\n");
    check("<![CDATA[", "\n");
    check("**a", "<p>**a</p>\n");
    check("~~a", "<p>~~a</p>\n");
    check("www.", "<p>www.</p>\n");
    check("http://", "<p>http://</p>\n");
    check("a@", "<p>a@</p>\n");
    check("```\nx", "<pre><code>x\n</code></pre>\n");
    check("~~~a\n\n\n", "<pre><code class=\"language-a\">\n\n</code></pre>\n");
    check("> ```\n> x", "<blockquote>\n<pre><code>x\n</code></pre>\n</blockquote>\n");
    check("- [", "<ul>\n<li>[</li>\n</ul>\n");
    check("| a |\n|--", "<table>\n<thead>\n<tr>\n<th>a</th>\n</tr>\n</thead>\n</table>\n");
    check("[a]: <b", "<p>[a]: &lt;b</p>\n");
    check("![a](b \"c", "<p>![a](b &#34;c</p>\n");
    check("`a\n\nb`\n", "<p>`a</p>\n<p>b`</p>\n");
    check("*a\n\nb*\n", "<p>*a</p>\n<p>b*</p>\n");
}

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
