# Jam Goblin developer commands.

# Build the app, the service and the agent tools, then start the app. `just dev` with JAMGOBLIN_HOME=<folder> starts with no games, settings or toolchain.
dev *args:
    cargo build -p jg-app -p jg-service -p jg-mcp
    cargo run -p jg-app -- {{ args }}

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

# The sandbox probes with a real agent CLI: `just probe claude`, or `just probe codex <data folder of Jam Goblin>/codex`. Needs a login, and uses the subscription for one short turn.
probe cli codex_home="":
    JG_PROBE_CLI="$(command -v {{ cli }})" {{ if codex_home != "" { "JG_PROBE_CODEX_HOME='" + codex_home + "'" } else { "" } }} cargo test -p jg-drivers --test session -- --ignored --nocapture a_real_agent_stays_in_the_sandbox

# Regenerate the logs and media of every fixture from its script.toml (needs Python 3.11 and Pillow).
fixtures:
    for dir in fixtures/*/; do python3 tools/fixtures/make_logs.py "$dir" && python3 tools/fixtures/make_media.py "$dir"; done

# Load every fixture and compare it with its expect.toml.
fixtures-check:
    cargo test -p jg-store --test fixtures

# Build the debug app with the GPUI Kit driver and save screenshots to shots/<os>/.
shots fixture="":
    cargo build -p jg-service -p jg-app --features jg-app/driver
    cargo run -p jg-shots -- {{ if fixture != "" { "--fixture " + fixture } else { "" } }}

# As shots, then list the screens that differ from shots-baseline/macos/ in shots/<os>/changed.txt.
shots-compare fixture="":
    cargo build -p jg-service -p jg-app --features jg-app/driver
    cargo run -p jg-shots -- --compare {{ if fixture != "" { "--fixture " + fixture } else { "" } }}

# Download the macOS shots of a CI run and make them the baseline.
shots-accept run-id:
    rm -rf shots/macos
    gh run download {{ run-id }} -n shots-macos -D shots/macos
    rm -rf shots-baseline/macos
    mkdir -p shots-baseline
    cp -R shots/macos shots-baseline/macos
    rm -f shots-baseline/macos/changed.txt

# The template, end to end: install the real toolchain in <work>/home, make a game, build it for the web, then run the engine check, replay and screenshot (JG_NO_GPU=1 skips it), and play a take two times on the stage. Needs the network and about 10 GB.
template work:
    JG_TEMPLATE_WORK="{{ work }}" cargo test -p jg-service --test protocol -- --ignored --nocapture a_new_game_builds_with_a_real_toolchain
    JG_TEMPLATE_WORK="{{ work }}" JG_TOOLCHAIN="{{ work }}/home/data/toolchain" cargo test -p jg-engine-bevy --test template -- --ignored --nocapture
    JG_GAME="{{ work }}/stage/game{{ if os() == "windows" { ".exe" } else { "" } }}" cargo test -p jg-stage --test game -- --ignored --nocapture

# Opens a web build of a new game in Chrome with no window, presses Play, and fails when the world is not drawn. CHROME is the browser's program file. The picture goes to <picture>.
web-check folder picture:
    node --experimental-websocket tools/web_check.mjs "{{ folder }}" "{{ picture }}"
