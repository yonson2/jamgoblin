# Jam Goblin developer commands. Later steps add dev, coverage, fixtures, shots-compare and the art recipes.

# Run every test.
test:
    cargo test --workspace

# Run before every commit.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    just test
    cargo deny check licenses

# Build the debug app with the GPUI Kit driver and save screenshots to shots/<os>/.
shots:
    cargo build -p jg-app --features driver
    cargo run -p jg-shots
