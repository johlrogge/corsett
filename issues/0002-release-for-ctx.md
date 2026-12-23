---
status: done
needs: [1, 3, 4]
---

# Release a version that ctx can depend on

Joakim, 2026-12-23 (ctx's question 636): ctx should depend on corsett as a crate, not by path (ctx's #11). Today `Cargo.toml` has no description, license, repository or readme, and the repo has no LICENSE file, so `cargo publish` would refuse it.

Plan it with the operator: crates.io (the name `corsett` is free today) or a pinned git tag on github.com/johlrogge/corsett; which license; a README and a CHANGELOG; RELEASING.md with the steps (agents never push or publish). Then prepare 0.1.0 and stop before the tag.

Done when ctx can depend on a released corsett.

The release files are in and 0.1.0 is prepared (feature/release-0.1.0), stopping before the tag.

ctx, 2026-12-23 (message 838): ctx develop depends on corsett v0.1.0 by git tag and builds (686e992).
