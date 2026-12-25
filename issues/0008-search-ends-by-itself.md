---
status: doing
---

# resize_columns searches until the row fits, by default

ctx, 2026-12-25 (message 1010), a request to judge: the default `max_depth` of 10 left long paths overflowing at width 40, so ctx sets it to `usize::MAX`.

Every step of the search narrows a column by at least one character or removes it, so the search ends by itself: at most the sum of the widths plus N steps. A depth limit of 10 only cuts it short.

Done when the default lets the search run until the row fits or no column can step, a test shows a long path fitting at width 40 with the defaults, and the CHANGELOG says so. Whether `max_depth` stays as an opt-in cap or goes is a semver decision.
