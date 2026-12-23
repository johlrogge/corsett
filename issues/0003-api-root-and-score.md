---
status: open
---

# Crate root exports ColumnSizingConfig; Score has one constructor

Joakim, 2026-12-23 (question 659): settle the API before 0.1.0.

- Export `ColumnSizingConfig` from the crate root: callers can't name what `build()` returns.
- Remove `Score::new`; `Score::from_f32` and `From<f32>` stay.
- `next_shorten_worse_than` docs: returns a strictly worse score, or None.

Done when these are in develop with tests, and ctx needs no change.
