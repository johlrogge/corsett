---
status: doing
---

# Column shortening shortens the column that loses least first

Joakim, 2026-12-23 (question 846, part 5): fix it in 0.2.0.

Found by the architect while designing #5: `find_best_solution_for_beam` in `src/tabular.rs` keeps the last improving candidate in the beam, which is the lower-scored one. That contradicts the README's "the one that loses least first". Fixing it changes outputs.

Done when, at each step, the candidate kept is the one with the highest score (ties broken deterministically), a test shows a case where today's choice differs, and README and CHANGELOG agree with the code.
