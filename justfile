# Jam Goblin developer commands. Later steps add dev, shots-compare and the art recipes.

# Run every test.
test:
    cargo test --workspace

# Run before every commit.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    just test
    cargo deny check licenses

# Line coverage of the domain and the store (85% minimum).
coverage:
    cargo llvm-cov --fail-under-lines 85 -p jg-domain -p jg-store

# Regenerate the logs and media of every fixture from its script.toml (needs Python 3.11 and Pillow).
fixtures:
    for dir in fixtures/*/; do python3 tools/fixtures/make_logs.py "$dir" && python3 tools/fixtures/make_media.py "$dir"; done

# Load every fixture and compare it with its expect.toml.
fixtures-check:
    cargo test -p jg-store --test fixtures

# Build the debug app with the GPUI Kit driver and save screenshots to shots/<os>/.
shots:
    cargo build -p jg-service -p jg-app --features jg-app/driver
    cargo run -p jg-shots
