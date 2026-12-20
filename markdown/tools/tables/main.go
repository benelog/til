package main

import (
	"fmt"
	"os"
	"sort"
	"strings"
	"unicode"
)

func rstr(s string) string {
	var b strings.Builder
	b.WriteByte('"')
	for _, r := range s {
		if r >= 0x20 && r < 0x7f && r != '"' && r != '\\' {
			b.WriteRune(r)
		} else {
			fmt.Fprintf(&b, "\\u{%x}", r)
		}
	}
	b.WriteByte('"')
	return b.String()
}

func ranges(pred func(rune) bool, from rune) []rune {
	var out []rune
	start := rune(-1)
	for r := from; r <= unicode.MaxRune+1; r++ {
		ok := r <= unicode.MaxRune && pred(r)
		if ok && start < 0 {
			start = r
		} else if !ok && start >= 0 {
			out = append(out, start, r-1)
			start = -1
		}
	}
	return out
}

func emitRanges(w *strings.Builder, name, doc string, rs []rune) {
	fmt.Fprintf(w, "/// %s\n/// Each pair is an inclusive range, in ascending order.\npub const %s: &[u32] = &[\n", doc, name)
	for i := 0; i < len(rs); i += 2 {
		if i%12 == 0 {
			w.WriteString("    ")
		}
		fmt.Fprintf(w, "0x%x, 0x%x,", rs[i], rs[i+1])
		if i%12 == 10 || i+2 >= len(rs) {
			w.WriteString("\n")
		} else {
			w.WriteString(" ")
		}
	}
	w.WriteString("];\n\n")
}

func main() {
	var w strings.Builder
	w.WriteString("//! Tables generated from goldmark v1.8.5 and Go's `unicode` package; do not edit by hand.\n\n")

	// entities
	type ent struct{ name, chars string }
	var ents []ent
	cn, cc := 0, 0
	for i := 0; i < _html5entitiesLength; i++ {
		tn := cn + int(_html5entitiesNameIndex[i])
		tc := cc + int(_html5entitiesCharactersIndex[i])
		ents = append(ents, ent{_html5entitiesName[cn:tn], string(_html5entitiesCharacters[cc:tc])})
		cn, cc = tn, tc
	}
	sort.Slice(ents, func(i, j int) bool { return ents[i].name < ents[j].name })
	w.WriteString("/// Names of the HTML5 named character references, without `&` and `;`, in byte order.\npub const ENTITY_NAMES: &[&str] = &[\n")
	for _, e := range ents {
		fmt.Fprintf(&w, "    %s,\n", rstr(e.name))
	}
	w.WriteString("];\n\n/// What each name in `ENTITY_NAMES` stands for, at the same index.\npub const ENTITY_CHARS: &[&str] = &[\n")
	for _, e := range ents {
		fmt.Fprintf(&w, "    %s,\n", rstr(e.chars))
	}
	w.WriteString("];\n\n")

	emitRanges(&w, "PUNCT", "Code points from U+0080 up that are punctuation or symbols (general categories P and S).",
		ranges(func(r rune) bool { return unicode.IsPunct(r) || unicode.IsSymbol(r) }, 0x80))
	emitRanges(&w, "LETTER_NUMBER", "Code points from U+0080 up that are letters or numbers (general categories L and N).",
		ranges(func(r rune) bool { return unicode.IsLetter(r) || unicode.IsNumber(r) }, 0x80))

	// case folding
	type fold struct {
		from rune
		to   string
	}
	var folds []fold
	ct := 0
	for i := 0; i < _unicodeCaseFoldingLength; i++ {
		tt := ct + int(_unicodeCaseFoldingToIndex[i])
		if _unicodeCaseFoldingFrom[i] >= 0xb5 {
			folds = append(folds, fold{_unicodeCaseFoldingFrom[i], string(_unicodeCaseFoldingTo[ct:tt])})
		}
		ct = tt
	}
	sort.Slice(folds, func(i, j int) bool { return folds[i].from < folds[j].from })
	w.WriteString("/// Code points from U+00B5 up that full case folding changes, in ascending order.\npub const FOLD_FROM: &[u32] = &[\n")
	for i, f := range folds {
		if i%10 == 0 {
			w.WriteString("    ")
		}
		fmt.Fprintf(&w, "0x%x,", f.from)
		if i%10 == 9 || i == len(folds)-1 {
			w.WriteString("\n")
		} else {
			w.WriteString(" ")
		}
	}
	w.WriteString("];\n\n/// What each code point in `FOLD_FROM` folds to, at the same index.\npub const FOLD_TO: &[&str] = &[\n")
	for i, f := range folds {
		if i%8 == 0 {
			w.WriteString("    ")
		}
		fmt.Fprintf(&w, "%s,", rstr(f.to))
		if i%8 == 7 || i == len(folds)-1 {
			w.WriteString("\n")
		} else {
			w.WriteString(" ")
		}
	}
	w.WriteString("];\n")
	os.Stdout.WriteString(w.String())
}
