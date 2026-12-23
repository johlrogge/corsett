---
status: done
---

# Path columns shorten by balancing segments, without panics

Joakim, 2026-12-23 (questions 659, 686): settle the API before 0.1.0.

- `PathShortener` does path shortening; `PathColumn` is just the path, and `as_ref` no longer panics.
- Today a `PathColumn` shrinks by exactly one character in `resize_columns`; fix it.
- `PathColumn::new(path)` and `PathColumn::with_home(path, home)` replace `from_path`, which is removed. The library never reads `$HOME`.
- Remove `PathSegment`, `render()`, `total_len()`.

Done when these are in develop with tests. ctx changes one line, to `with_home`.
