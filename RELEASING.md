# Releasing corsett

corsett uses git flow: `master` holds releases, `develop` is where work
lands, and a release is a tag `vX.Y.Z` on `master`, on
github.com/johlrogge/corsett. crates.io comes later.

`git flow init -d` sets it up in a fresh clone; then
`git config gitflow.prefix.versiontag v`.

## Features

1. `git flow feature start <name>` branches `feature/<name>` off `develop`.
2. Work, commit, and have the branch reviewed.
3. `git flow feature finish <name>` merges it into `develop`.

## A release

Agents never push or publish, and finish a release only after the
operator's OK on Ludwig's page.

1. `git flow release start X.Y.Z` branches `release/X.Y.Z` off `develop`.
2. On the branch: set `version` in `Cargo.toml` and the date of
   `## [X.Y.Z]` in `CHANGELOG.md`, then run `just release-check` (check,
   test, lint, and the files the package would ship: only the crate's
   files belong there). Once crates.io is used: `cargo publish --dry-run`.
3. Ask the operator for the OK to finish.
4. `git flow release finish -m vX.Y.Z X.Y.Z` merges the branch into
   `master` and `develop`, and tags `vX.Y.Z`.

## The operator

1. Pushes `master`, `develop` and the tag: `git push origin master develop vX.Y.Z`.
2. Once crates.io is used: `cargo publish`.

## Then

Dependants, such as ctx, bump their `tag` to `vX.Y.Z`.
