# List the recipes
default:
    @just --list

# Type check and build everything
check:
    cargo check --all-targets

# Run the tests
test:
    cargo test

# Formatting and lint
lint:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings

# Format the code
fmt:
    cargo fmt

# List local issues; `just issues --all` includes done ones
issues *args:
    @ludwig issues {{args}}
