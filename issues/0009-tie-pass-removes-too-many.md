---
status: doing
---

# The tie pass removes no more columns than needed

Found in the design of #7, 2026-12-26; Joakim chose to file it (question 1145).

The tie pass applies the changes between the level above ℓ* and ℓ* smallest first, until the row fits. When those changes are removals, it can remove more columns than needed: with columns freeing 1, 1 and 5 characters against a need of 5, it removes the two small ones, and then the third, although removing the 5 alone would do. Since #7, the room the extra removals free goes to the shown columns, so fixing this changes outputs again.

Done when the tie pass removes as few columns as it needs to fit, with a test for the 1, 1, 5 case.
