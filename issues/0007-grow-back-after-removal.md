---
status: doing
---

# Columns grow back into room a removed column frees

Found in review of #5, 2026-12-23. Left out of 0.2.0 by Joakim (question 846's plan: "Left out: growing other columns again after a removal").

The search is greedy: a `Never` "hello" and a `BelowScore(SUBSTANTIAL)` "world" at width 5 give `["hell", ""]`. "hello" is shortened before "world" can be removed, and isn't given its character back once the removal frees the room, although `["hello", ""]` fits.

Done when, after the search, columns take back shortenings that still fit, and that case gives `["hello", ""]`.
