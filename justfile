watch:
    cargo watch -x check -x test -x build -x clippy

lint:
    cargo clippy

test test-name='':
    cargo test {{test-name}}
