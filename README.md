# corsett

Shortens text and fits rows into terminal columns.

corsett does two things:

- **Shortens one value.** Each shortening algorithm offers ever shorter
  lengths, each scored by how much of the original it keeps:
  - `FreeText` cuts text off at the end.
  - `RightEllipsis` and `LeftEllipsis` wrap another algorithm and mark the
    cut with a character such as `…`.
  - `PathShortener` shortens a path by balancing its segment lengths, keeps
    a leading `/`, and never goes below one character per non-empty segment.
    `PathColumn::with_home` writes the home directory as `~`; corsett never
    reads the environment, so the caller passes the home directory in.
  - `WithIcon` wraps another algorithm and shows a single icon once the
    score drops to a threshold.
  - `MinLength` wraps another algorithm and offers only lengths above a
    minimum.
- **Fits rows into a terminal width.** `resize_columns` takes rows of
  shortenable cells and shortens the columns: it finds the highest score
  every cell can keep with the row, with a gap between columns, still
  fitting the width, however many characters must go.
  A column with `RemovalPolicy::BelowScore(s)` is removed, in every row,
  rather than shortened below `s`: a removed column is `""` and takes no
  gap. Once removals are decided, the shown columns are searched again
  with them fixed, and the room the removals free goes back evenly by
  score. A column that can't shrink further is kept, and shortening never
  empties a column. When nothing fits, it returns the narrowest result it
  found, which may be wider than the width.

## Examples

One value on its own:

```rust
use corsett::{PathColumn, Shorten};

let path = PathColumn::with_home("/home/u/projects/corsett", "/home/u");
assert_eq!(path.as_ref(), "~/projects/corsett");
assert_eq!(path.do_shorten(12), "~/proje/cors");
```

Rows fitted into 30 columns, with a gap of one between columns:

```rust
use corsett::shortener::{FreeText, RightEllipsis};
use corsett::{
    ColumnSizingConfigBuilder, PathColumn, RemovalPolicy, Row, Shorten, ShortenAny,
    resize_columns,
};

// A value is shortened by the algorithm its type names.
struct Title(String);

impl AsRef<str> for Title {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Shorten for Title {
    type Algorithm = RightEllipsis<'…', FreeText>;
}

// A row has one cell per column.
struct Repo {
    path: PathColumn,
    title: Title,
}

impl Row<2> for Repo {
    fn get_cell(&self, index: usize) -> &dyn ShortenAny {
        match index {
            0 => &self.path,
            _ => &self.title,
        }
    }
}

let rows = [Repo {
    path: PathColumn::with_home("/home/u/projects/corsett", "/home/u"),
    title: Title("Shortens text and fits rows".to_owned()),
}];

let config = ColumnSizingConfigBuilder::new()
    .terminal_width(30)
    .gap_size(1)
    .removal_policies([RemovalPolicy::Never, RemovalPolicy::Never])
    .build();

let [path, title] = &resize_columns(config, &rows)[0];
assert_eq!((path.as_str(), title.as_str()), ("~/proj/cors", "Shortens text and…"));

// resize_columns adds no gaps; the caller joins the columns with the gap
// and skips a column that is empty in every row, as a removed column is.
assert_eq!(format!("{path} {title}"), "~/proj/cors Shortens text and…");
```

## Using it

corsett is released as git tags on GitHub:

```toml
[dependencies]
corsett = { git = "https://github.com/johlrogge/corsett", tag = "v0.3.0" }
```

What changed in each release is in [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <https://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
