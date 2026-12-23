# Releasing corsett

A release is a git tag `vX.Y.Z` on `master`, on
github.com/johlrogge/corsett. crates.io comes later.

## Agents

Agents never push, tag or publish.

1. Branch `release/X.Y.Z` off `develop`.
2. Set `version` in `Cargo.toml` and the date of `## [X.Y.Z]` in
   `CHANGELOG.md`.
3. Run `just release-check`: check, test, lint, and the list of files the
   package would ship. Only the crate's files belong there.
4. Once crates.io is used: `cargo publish --dry-run`.
5. Merge the release branch into `master` and into `develop`, locally.

## The operator

1. Push `master` and `develop`.
2. Tag `vX.Y.Z` on `master` and push the tag.
3. Once crates.io is used: `cargo publish`.

## Then

Dependants, such as ctx, bump their `tag` to `vX.Y.Z`.
