# Fixture tools

These scripts write the generated parts of the fixture repositories in `fixtures/`. Their output is committed,
so tests and CI never run them. They use no network.

- `make_logs.py fixtures/<name>` reads `script.toml` and writes `.jamgoblin/runs/*.jsonl` and
  `.jamgoblin/chat/*.jsonl` (event log v0). It writes `run_started` for each run, and `run_started` and
  `run_ended` around each producer run in a chat.
- `make_media.py fixtures/<name>` reads `script.toml` and writes the media files (flat PNG shapes and short WAV
  tones), their sidecars and their rights records. It needs Pillow.

`just fixtures` runs both for every fixture. The output is the same on every run. The hand-written files
(`jamgoblin.toml`, tasks, decisions, reviews, `expect.toml`) are edited by hand.

## `script.toml`

- `start`: the time of second 0, for example `"2026-12-16T10:00:00Z"`.
- `[[run]]`: `id`, `task` (optional), `role`, `model` and `session` (optional), with `[[run.event]]` tables. Each event has `at_s`
  (seconds after `start`), `kind` and the fields of that kind.
- `[[chat]]`: `date` and `model`, with `[[chat.turn]]` tables, each with `run`, `at_s`, `role` and `text`.
- `[[media]]`: `path`, `kind` (`image` or `audio`), `sources` (optional), `sidecar` (default: true in
  `art-src/` and `audio-src/`), `rights` (`yes`, `no`, `unknown`, `broken` or `none`; default `yes`),
  `stale` (default false: when true, the record holds the hash of other bytes), and optional `plan`,
  `evidence` and `prompt`.

Times inside events, like `until`, are strings.
