# Changelog

All notable changes to corsett are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and corsett
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.0] - 2026-12-26

### Fixed

- #9: `resize_columns` removes no more columns than it needs to fit.
  Between the level that fits and the one above it, it takes the fewest
  changes that make the row fit, then the set leaving the widest row,
  then the lowest column indexes; before, it took the changes one at a
  time, smallest first, until the row fitted. For example, `"x"`, `"ab"`,
  `"cd"` and `"efghij"` at gap 0 and width 5, all but the first
  `BelowScore(PERFECT)`, give `["x", "ab", "cd", ""]` where 0.4.0 gave
  `["x", "", "", ""]`.
- Shortenings that tie follow the same rule: three columns that each
  shorten by 1, 1 and 5 at one score, against a need of 5, now shorten
  only the third, where 0.4.0 shortened all three.
- The search for the fewest changes is exact, so its cost grows
  exponentially with the number `m` of columns that tie at one level: up
  to `2^m` layouts, about `C(m, m/2)` at the worst size alone. It suits
  terminal-sized rows of around a dozen columns; 20 tying columns can
  mean about 185 000 layouts, and 30 about 155 million.

## [0.4.0] - 2026-12-26

### Fixed

- `resize_columns` hands the room a removal frees back to the shown
  columns (#7). Once the search has decided which columns are removed,
  the shown columns are searched again with those removals fixed, and
  the room goes back evenly by score. Outputs change only where a column
  was removed: the same columns are removed, and the shown ones are as
  wide or wider. For example, a `Never` `"hello"` and a
  `BelowScore(SUBSTANTIAL)` `"world"` at width 5 give `["hello", ""]`
  where 0.3.0 gave `["hell", ""]`.

## [0.3.0] - 2026-12-25

### Changed

- `resize_columns` searches by level instead of by steps: it finds the
  highest score every cell can keep with the row still fitting, shortens
  each column to the widest of its cells at that score, and breaks ties
  between columns that lose the same as before: the widest row first,
  then the lowest column index. Each cell is rendered at its best offer
  that fits its column.
- A `BelowScore(s)` column is removed only after every column's
  shortenings scoring exactly `s` were tried, and before any column is
  shortened below `s`. 0.2.0 tied a removal at `s` against a shortening
  at `s` by fitted width, so it could remove a column while another could
  still shorten at `s`.
- Outputs can differ from 0.2.0, for two reasons: the step search skipped
  lengths a shortener offers, so it shortened further than needed or
  removed a column that fit at its threshold; and `FreeText` skipped
  lengths too (see Fixed). For example, `"hello world"` with
  `BelowScore(INFORMATIVE)` fits 7 columns as `"hello w"` where 0.2.0
  removed it, and the README's title at width 30 is `"Shortens text
  and…"` where 0.2.0 gave `"Shortens text an…"`.
- `ShortenAlgorithm::next_shorten_worse_than` documents its contract: it
  returns the longest result the algorithm offers scoring strictly below
  `score`, takes any score from 0 to 10000, and is monotone: a higher
  `score` never gives a lower-scoring result, and for one text a longer
  result never scores lower. This is a stricter rule for third-party
  algorithms.
- `resize_columns` counts offers that break that contract, by not scoring
  below the threshold asked for or by emptying a non-empty cell, as no
  offer.

### Deprecated

- `ColumnSizingConfigBuilder::max_depth` does nothing: the search ends by
  itself, so there is no depth to limit. Callers can drop the call.

### Fixed

- #8: with the defaults, `resize_columns` fits a row however many
  characters must go; the default `max_depth` of 10 left long paths
  wider than the width.
- `WithIcon` returns `None` at `Score::USELESS`: its icon scores USELESS,
  which is not below it.
- `WithIcon` offers its icon at every score above USELESS when the wrapped
  algorithm has nothing above the threshold; before, it offered the icon
  at or below the threshold but nothing above it.
- `WithIcon` offers no icon for text of one character or less, where the
  icon would not shorten it.
- `WithIcon::do_shorten` renders the icon only for the icon's own offer:
  text that fits is returned as is, and a one-character result of the
  wrapped algorithm is rendered as text, not as the icon.
- `FreeText` computes in 128 bits, so very long text can't overflow on
  32-bit targets.
- `FreeText` returns the longest length scoring below `score`, rounding up
  where it rounded down, so it steps one character at a time. This makes
  `LeftEllipsis` and `RightEllipsis` monotone: at full score on some
  lengths they offered a shorter result than just below it.

## [0.2.0] - 2026-12-24

### Added

- `resize_columns` applies removal policies: a `BelowScore(s)` column is
  removed, in every row, rather than shortened below `s`; a removed column
  is `""` and takes no gap. A column that can't shrink further is kept.

### Changed

- Shortening never empties a column: a column that is not removed stays at
  least one character wide. In 0.1.0 a `Never`
  column could shrink to `""`.
- `resize_columns` counts `gap_size` between visible columns; a column of
  width 0 takes no gap.
  The default `gap_size` is 1, so a caller who never sets it now gets one
  column reserved between each two columns, and narrower cells than in
  0.1.0.

### Fixed

- Column shortening now shortens the column that loses least first: each
  step keeps the candidate with the highest score, then the widest row,
  then the lowest column index, and tries every column, so columns that
  can't shorten no longer stop the search early. Outputs can differ from
  0.1.0.

## [0.1.0] - 2026-12-23

The first release.

### What 0.1.0 offers

- `Shorten`, `ShortenAny` and `ShortenAlgorithm`: a value names the
  algorithm that shortens it; each offer is a `ShortenResult`, a length and
  a `Score` of how much of the original it keeps.
- `Score` and `ScoreLevel`: scores in basis points, with named levels from
  `USELESS` to `PERFECT`.
- Shortening algorithms in `corsett::shortener`: `FreeText`,
  `RightEllipsis` and `LeftEllipsis`, `WithIcon`, `MinLength`, and
  `PathShortener` for `PathColumn`.
- `resize_columns`, with `Row`, `ColumnSizingConfigBuilder`,
  `ColumnSizingConfig` and `RemovalPolicy`: fits rows into a terminal
  width by shortening columns.

### Known limitations

- `resize_columns` does not yet apply removal policies or the gap size
  from `ColumnSizingConfig`.

### API settled before the first release

- Export `ColumnSizingConfig` from the crate root.
- Add `Score::from_fraction_floor(part, whole)`: rounds down to a basis
  point. Remove `Score::new`; use `Score::from_f32` or `From<f32>`.
- `next_shorten_worse_than` returns a strictly worse score, or `None`;
  `FreeText` keeps that at any text length.
- Remove `PathSegment`, `PathColumn::from_path`, `PathColumn::render`,
  `PathColumn::total_len`.
- Add `PathColumn::new(path)` (keeps the path as given) and
  `PathColumn::with_home(path, home)` (writes home as `~`); the library
  never reads the environment. ctx's migration:
  `PathColumn::from_path(p)` →
  `PathColumn::with_home(p, &std::env::var("HOME").unwrap_or_default())`.
- `PathColumn::as_ref` returns the path instead of panicking;
  `PathShortener` balances segment lengths, keeps a leading `/`, and never
  goes below one character per non-empty segment.
- Fix: path columns shrank by only one character in `resize_columns`.

[0.5.0]: https://github.com/johlrogge/corsett/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/johlrogge/corsett/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/johlrogge/corsett/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/johlrogge/corsett/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/johlrogge/corsett/releases/tag/v0.1.0
