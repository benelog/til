# What `til_markdown` was made with

These are not built by Bazel.
They are the tools of the port, kept as they were written, so that the tables and the tests can be made again.

| Path | What it is |
|---|---|
| `oracle/` | The Go pipeline that the renderer follows: goldmark 1.8.5 with GFM and hard wraps, then the bluemonday 1.0.27 policy. `go build` in it, then `oracle < file.md`; `oracle -batch` takes inputs separated by the byte 0x1e, and `oracle -raw` stops before bluemonday. |
| `tables/` | The Go program that wrote `../src/tables.rs`: the HTML5 entities, Unicode classes and case folding, from Go's own tables. |
| `gentests.py`, `tests_tail.rs` | Writes `tests.rs`: each input with what the oracle makes of it, and the hand-written tests at the end. |
| `batch/main.rs` | The renderer as a program that reads inputs separated by 0x1e, which `gentests.py` runs beside the oracle to check that the two agree before it writes a test. |

`gentests.py` looks for `oracle/oracle`, `md_batch` (built from `batch/main.rs`) and `dev/src/` under the directory that `MD_WORK` names, or its own.
The entries of the site that it read are in `../src/tests.rs` already, as `site_entries`.

The fuzzers and the corpora (CommonMark's spec examples and goldmark's extension tests) were not kept: the spec's examples come from `spec.json` of commonmark.org, and goldmark's from `extension/_test/` of its repository.
