---
status: doing
---

# resize_columns applies gap size and removal policies

Joakim, 2026-12-23 (question 717): release 0.1.0 with this as a known limitation, fix it for 0.2.

`ColumnSizingConfigBuilder` stores `gap_size` and `removal_policies`, but `resize_columns` never reads them: it compares the plain sum of cell lengths with `terminal_width`, puts no gap between columns and removes no column. ctx sets both. The test comment at `src/tabular.rs` ("col0 + gap + col1 <= 30") assumes a gap that isn't applied.

Done when the fitted width counts the gaps, a column whose score falls below its `BelowScore` policy is removed, and the 0.1.0 known limitation is gone from README and CHANGELOG.

Joakim, 2026-12-23 (question 846): build it in two slices, gap then removal. A removed column is `""` in every row, and the return type stays. `BelowScore(s)` removes a column only when its next shortening would score below `s`, not when it can't shrink further. When nothing fits, keep returning the narrowest result, and document it.
