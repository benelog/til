#!/usr/bin/env python3
"""Writes dev/src/tests.rs: each input below with what the Go pipeline (goldmark 1.8.5, bluemonday 1.0.27) makes of it."""
import subprocess, glob
import os
S = os.environ.get('MD_WORK', os.path.dirname(os.path.abspath(__file__)))
def lit(s):
    out = ['"']
    for ch in s:
        o = ord(ch)
        if ch == '"': out.append('\\"')
        elif ch == '\\': out.append('\\\\')
        elif ch == '\n': out.append('\\n')
        elif ch == '\r': out.append('\\r')
        elif ch == '\t': out.append('\\t')
        elif o < 0x20 or o == 0x7f or o in (0xa0, 0x3000, 0xfeff, 0xfffd, 0x2028): out.append('\\u{%x}' % o)
        else: out.append(ch)
    out.append('"')
    return ''.join(out)
site = [open(f, encoding='utf-8', newline='').read() for f in sorted(glob.glob(S+'/../data/md/*.md'))]
groups = [
 ('site_entries', 'The entries of the site as they were when this was written.', site),
 ('paragraphs_and_breaks', 'Every line of a paragraph ends in a `<br>`, and two spaces or a backslash change nothing but the spaces.', [
  'hello', 'one\ntwo\nthree\n', 'a  \nb\\\nc \nd\n\ne\n', 'a\\\n', '  indented\n   more\n', 'a\n\n\n\nb', 'last\\', 'trailing  ']),
 ('headings', 'ATX and setext headings.', [
  '# h1\n## h2 ##\n### h3 ###   \n#### h4 # #\n##### h5 #x\n###### h6\n####### h7\n#no\n#\n# \n', 'Title\n=====\n\nSub\ntitle\n---\n', '# *e* `c` [l](/u)\n', '===\n\n---\n\na\n    ---\n', '  # ind\n    # code\n']),
 ('emphasis', 'Emphasis, strong emphasis and their edge cases.', [
  '*a* **b** ***c*** _a_ __b__ ___c___\n', 'a*b*c a_b_c a__b__c snake_case_word\n', '*a **b** c* **a *b* c**\n', '* a *\n\n** a **\n\n*a *b\n', '***a* b** ***a** b*\n', '**한글**은 **한글**. *가*나\n', '*a\nb*\n', '*(a)*b _(a)_b a*"b"*c\n', '\\*a\\* \\_b\\_\n', '****a**** *a**b**c* __a_ b_\n']),
 ('strikethrough', 'GFM strikethrough, with one tilde or two.', [
  '~~a~~ ~b~ ~~~c~~~ ~~a~ ~a~~ a~~b~~c\n', '~~*a*~~ *~~a~~*\n', '~~a\n\nb~~\n']),
 ('code_spans', 'Code spans.', [
  '`a` ``b`c`` ` d ` `  e  ` ` `\n', '`<&"\'>` `a\\`\n', '`unclosed ``two` ```three``\n', '`a\nb` `a  \nb`\n', '`한글 코드`\n']),
 ('code_blocks', 'Fenced and indented code blocks, and what becomes of the info string.', [
  '```\ncode <b>\n```\n', '```go\nfmt.Println("x")\n```\n', '```c++\nx\n```\n', '```go lang\ny\n```\n', '~~~ a`b &amp;x\n<z>\n~~~\n', '``` 한글\nx\n```\n', '```\nunterminated\n\n  x\n', '````\n```\nx\n```\n````\n', '    code\n\tcode\n\n  \tmixed\n', '    a\n\n\n    b\n\n\nx\n    lazy\n', '   ```\n   a\n  b\n    c\n   ```\n', '> ```\n> a\nb\n']),
 ('lists', 'Bullet and ordered lists, tight and loose, nested, and where one may start.', [
  '- a\n- b\n\n* c\n+ d\n', '1. x\n2. y\n3) z\n', '3. a\n4. b\n', '- a\n\n- b\n', '- a\n  - b\n    - c\n\n  back\n', '* 설명: https://blog.benelog.net/x\n   * 중간에 시행 착오\n* 결과물 https://til.benelog.net/\n', '1. a\n\n   b\n\n       code\n2. c\n   > q\n', 'a\n- b\nc\n1. d\ne\n2. f\n', '- a\n-\n- c\n\n-\n\n  y\n', '-no\n\n1.no\n\n1234567890. no\n', '- - - e\n\n- * + f\n\n- # h\n', '-\ta\n\n1.\tb\n', '1234. foo\n    bar\n', '- a\n > q\n\n- b\n  ===\n']),
 ('task_lists', 'GFM task lists.', [
  '- [ ] a\n- [x] b\n- [X] c\n', '1. [ ] o\n', '- [  ] no\n- [x]no\n- [ ]\n', '- a\n  [ ] not first\n', '* [ ] *e*\n\n* [x] loose\n', '[ ] not in a list\n']),
 ('blockquotes', 'Block quotes, with lazy lines and things inside.', [
  '> a\nb\n> c\n\n> d\n>\n> e\n', '>f\n>>g\n> > > h\n', '> # h\n> - l\n> - m\n', '>\n', '   > three\n    > four\n', '> a\n---\n']),
 ('thematic_breaks', 'Thematic breaks.', ['***\n---\n___\n * * *\n- - -\n', '**\n--\n-*-\n***a\n']),
 ('tables', 'GFM tables. The alignment of a column is not written.', [
  '| a | b |\n|:--|--:|\n| 1 | 2 |\n| 3 |\n| 4 | 5 | 6 |\n', '|a|\n|-|\n', 'a|b\n-|-\n1|2\n', '| a |\n| - | - |\n', 'text\n| a | b |\n|---|:-:|\n| `x\\|y` | \\| |\n| *e* | [l](/u) |\nafter\n', '| a | b |\n|---|---|\n', '| 가 | 나 |\n|---|---|\n| 다 | 라 |\n', '- | a |\n  |---|\n  | 1 |\n', '| a |\n|---|\n> q\n']),
 ('links', 'Links: inline, with titles, by reference, and what is no link.', [
  '[a](/u) [b](/u "t") [c](/u \'t\') [d](/u (t)) [e]( /u ) [f](</u v> "t")\n', '[JEP 371: Hidden Classes](https://openjdk.org/jeps/371)로 추가\n', '[l][] [m] [n][o] [x]\n\n[l]: /l\n[m]: /m "mt"\n[O]: </o p> \'ot\'\n', '[a [b](/u) c](/v) [![i](/s)](/v) [*e* `c`](/u)\n', '[a](/u "plain title") [b](/u "a:b") [c](/u "한글 제목") [d](/u "it\'s")\n', '[a](#) [b]() [c](<>) [d](x#) [e](?)\n', '[r1]: /u1\n[r2]:\n/u2\n[r3]: /u3 "t3"\n[r4]: /u4\n"t4"\n[r5]: /u5 "t5" x\n\n[r1] [r2] [r3] [r4] [r5]\n', '[x]: /1\n[x]: /2\n[X]: /3\n\n[x] [X] [ x ]\n', '[ẞ]: /ss\n[ΑΓΩ]: /greek\n\n[SS] [ß] [αγω]\n', '[a](/u)(v) [a]](/u) [[a]](/u) [a](/u))\n', '[a](b(c)) [a](b(c) [a](b\\)c) [a](<b)c>) [a](b c)\n', '[a](/u\n"t") [a](\n/u\n) [a\nb](/u)\n']),
 ('urls', 'Only `http`, `https`, `mailto` and relative URLs are linked, written as Go writes them.', [
  '[x](javascript:alert(1)) [y](JAVASCRIPT:alert(1)) [z](vbscript:x) [f](file:///etc/passwd) [d](data:text/html;base64,AAAA) [i](data:image/png;base64,AAAA)\n',
  '[a](http://example.com) [b](HTTP://EXAMPLE.COM/Path?Q=1#Frag) [c](https://user:pw@host:8080/p) [d](mailto:me@example.com)\n',
  '[a](//example.com/x) [b](/abs) [c](rel/path) [d](../up) [e](?q=1) [f](#frag) [g](a:b) [h](a/b:c) [i](:x)\n',
  '[a](/한글/경로?쿼리=값#조각) [b](http://한글.com/) [c](/a b) [d](</a b>) [e](/a%20b) [f](/p%4g) [g](/p%)\n',
  '[a](/p&amp;q) [b](/p&#x41;q) [c](/p&copy;q) [d](/p\\&amp;q) [e](/p"q) [f](/p\'q) [g](/p<q>)\n',
  '[a](http://a.b:x/) [b](http://a.b:80:90/) [c](http://[::1]/) [d](http://a!b@host/) [e](http://h%C3%A9.com/) [f](http://ho%73t/)\n',
  '[a](http:) [b](http:/x) [c](http:///x) [d](ftp://x.y/z) [e](tel:+1234) [f](/x#a#b) [g](javascript&colon;alert(1)) [h](java\tscript:x)\n',
  '[a](javascript:x "only title") [b](&#106;avascript:x) [c](\\javascript:x) [d]( javascript:x) [e](jav&#x09;ascript:x)\n']),
 ('images', 'Images, whose `alt` is the plain text of what is inside.', [
  '![a](http://x/y.png) ![](x.png) ![a b](x.png "t") ![a *b* `c` [d](e)](x.png)\n', '![x](javascript:y "t") ![a&amp;b](x.png) ![a"b](x.png) ![한글](x.png) ![a:b](javascript:x)\n', '![a\nb](x.png)\n', '![a ![b](c) d](e) [![a](b)](c)\n', '![r] ![r][] ![s][r]\n\n[r]: /i.png "ti"\n']),
 ('autolinks', 'Autolinks in angle brackets, and bare URLs and addresses.', [
  '<http://a.b/c?d=e&f=g> <ftp://x.y> <a@b.co> <mailto:a@b.co> <javascript:alert(1)> <http://a b> <a@b>\n',
  'https://blog.benelog.net/call-by-value\n', '* https://chain.benelog.net\n* 설명 : https://blog.benelog.net/dolthub-app\n',
  'www.x.com www.x.com/a_b. http://x.y/z(1)). https://a.b/c?d=e&amp;f a@b.co, a.b@c.d.e.\n',
  'x@y.z- x@y.z_ a@b http://localhost:8080/ http://1.2.3.4/ http://A.B/ ftp://a.b/c\n',
  '(http://a.b/c) (www.a.b) ~http://a.b~ "http://a.b" http://a.b/c&copy; http://a.b/x;y; www.foo@bar.com\n',
  '한글http://a.b/c 한글 http://a.b/한글 http://a.b/c?!. http://a.b/c**\n', '[x http://a.b y](/z) [http://a.b] http://a.b/<x>\n']),
 ('raw_html', 'Raw HTML is left out, and so are the scripts that it may carry.', [
  '<div>\nhi\n</div>\n\nx <b>y</b> z <i class="c">w</i> <br/> <!-- c --> <?pi?> <!DOCTYPE x> <![CDATA[x]]>\n',
  '<script>\nalert(1)\n</script>\nafter\n', '<img src=x onerror=alert(1)>\n\nx <img src=x onerror=alert(1)> y\n\n<iframe src="javascript:1">\n',
  '<pre>\nx\n\ny\n</pre>\n\n<style>a{}</style>\n\n<!-- c\n\nd -->\nok\n', '< a> <1> <a b=> <a \'x\'> a < b > c\n', 'a <!-- unclosed\nb <a href="x\nc\n', '<custom-tag a="b">\n*a*\n\n</custom-tag>\n\ntext\n<custom>\n',
  '<svg onload=alert(1)>\n\n<a href="javascript:alert(1)">x</a>\n\n<math><mi//xlink:href="data:x,<script>alert(1)</script>">\n', '</textarea><script>alert(1)</script>\n']),
 ('escapes_and_entities', 'Backslash escapes and character references, and what is escaped on the way out.', [
  '"q" it\'s &amp; &copy; &#39; &quot; < > & \'x\' a<b a>b a&b\n', '\\*a\\* \\_ \\\\ \\a \\한 \\& \\&amp; &nosuch; &#65; &#x41; &#X41;\n', '&#0; &#xD800; &#1114112; &#x110000; &#12345678; &#x1234567; &; &#; &#x; &amp &AMP;\n', '&lt;script&gt;alert(1)&lt;/script&gt; &#60;b&#62; \\<b\\>\n', '\\', '\\\n', 'a\\', '&', '&#', '\\\\\\', ' \\ ']),
 ('unicode', 'Text in other scripts, and characters that are white space or punctuation only in Unicode.', [
  '한글 문단입니다.\n두 번째 줄 **강조**와 `코드`, [링크](https://예시.한국/경로).\n', '\ufeffbom\n\n\u00a0nbsp\u00a0\n\n*\u00a0a\u00a0*\n\n**a**\u3000**b**\n', '_a_—_b_ “*q*” «*r*» *€*a a*€*\n', 'C++에서는 int&과 같이 표현\nC#에는 ref로 명시한다.\n', '😀 *😀* [😀](/😀 "😀")\n']),
 ('line_endings_and_control', 'Carriage returns, NUL, tabs and other control characters.', [
  'a\r\nb\r\n\r\nc\r\n', 'a  \r\nb\\\r\nc\rd\n', '- a\r\n- b\r\n\r\n```\r\nx\r\n```\r\n', 'a\x00b `c\x00d`\n\n    e\x00f\n\n[g\x00](/h\x00 "i\x00")\n', '\x00', 'tab\there\n\n\ttab code\n\n>\t\tq\n\n-\t\tc\n', 'a\x0bb\x0cc\n\n\x0b\n\n# h\x0b\n', 'a\x7fb\x01c\x1bd\n']),
 ('unfinished', 'Input that ends where something is still open.', [
  '', '\n', '   \n\t\n  \n', '*', '_', '`', '[', ']', '![', '<', '>', '#', '-', '1.', '```', '~~~', '|', '|-|', 'x\n===', '- ', '> ', '[a](', '[a](b', '[a](b "c', '[a][', '[a]:', '[a]: b "c', '<a', '<a b="c', '<!--', '<?', '<![CDATA[', '**a', '~~a', 'www.', 'http://', 'a@', '```\nx', '~~~a\n\n\n', '> ```\n> x', '- [', '| a |\n|--', '[a]: <b', '![a](b "c', '`a\n\nb`\n', '*a\n\nb*\n']),
]
flat = [t for _, _, ts in groups for t in ts]
assert all('\x1e' not in t for t in flat)
out = subprocess.run([S+'/oracle/oracle', '-batch'], input='\x1e'.join(flat).encode('utf-8'), capture_output=True).stdout.split(b'\x1e')
got = subprocess.run([S+'/md_batch'], input='\x1e'.join(flat).encode('utf-8'), capture_output=True).stdout.split(b'\x1e')
w = []
w.append('''//! What `render` writes, against what goldmark 1.8.5 with bluemonday 1.0.27 wrote for the same input: the expected
//! strings below are that pipeline's output, but for the tests at the end, which say so.

use super::render;

fn check(source: &str, expected: &str) {
    assert_eq!(render(source), expected);
}
''')
k = 0
for name, doc, ts in groups:
    w.append('\n/// %s\n#[test]\nfn %s() {\n' % (doc, name))
    for t in ts:
        e = out[k].decode('utf-8'); g = got[k].decode('utf-8'); k += 1
        if e != g: print('MISMATCH in', name, repr(t))
        w.append('    check(%s, %s);\n' % (lit(t), lit(e)))
    w.append('}\n')
w.append(open(S+'/tests_tail.rs', encoding='utf-8').read())
open(S+'/dev/src/tests.rs', 'w', encoding='utf-8').write(''.join(w))
print('cases', k)
