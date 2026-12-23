---
status: done
---

# The code passes `just lint`

Onboarding to Ludwig, 2026-12-23: `just check` and `just test` (67 tests) pass and rustfmt is clean, but clippy with `-D warnings` finds one place: "this `match` expression can be replaced with `?`".

Done when `just lint` passes on develop.
