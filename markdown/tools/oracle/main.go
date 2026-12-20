package main

import (
	"bytes"
	"io"
	"os"

	"github.com/microcosm-cc/bluemonday"
	"github.com/yuin/goldmark"
	"github.com/yuin/goldmark/extension"
	"github.com/yuin/goldmark/renderer/html"
)

func main() {
	md := goldmark.New(
		goldmark.WithExtensions(extension.GFM),
		goldmark.WithRendererOptions(html.WithHardWraps()),
	)
	p := bluemonday.UGCPolicy()
	p.AllowAttrs("type", "checked", "disabled").OnElements("input")
	p.AllowAttrs("class").Matching(bluemonday.SpaceSeparatedTokens).OnElements("code", "pre", "span", "ul", "li")
	p.AllowElements("table", "thead", "tbody", "tr", "th", "td")
	src, _ := io.ReadAll(os.Stdin)
	var buf bytes.Buffer
	if len(os.Args) > 1 && os.Args[1] == "-batch" {
		var out bytes.Buffer
		for _, rec := range bytes.Split(src, []byte{0x1e}) {
			var b bytes.Buffer
			if err := md.Convert(rec, &b); err != nil {
				panic(err)
			}
			out.Write(p.SanitizeBytes(b.Bytes()))
			out.WriteByte(0x1e)
		}
		os.Stdout.Write(out.Bytes())
		return
	}
	if len(os.Args) > 1 && os.Args[1] == "-raw" {
		md.Convert(src, os.Stdout)
		return
	}
	if err := md.Convert(src, &buf); err != nil {
		panic(err)
	}
	os.Stdout.Write(p.SanitizeBytes(buf.Bytes()))
}
