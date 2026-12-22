# Recorded agent sessions

The driver tests read these files. Each line is what the agent's CLI printed.

- `claude/producer.jsonl`: a producer turn that calls `create_task` and answers.
- `claude/worker.jsonl`: a worker turn with an edit, a shell command that works and one that fails.
- `claude/interrupted.jsonl`: a worker turn that the driver stopped during a shell command.

These were recorded on 2026-12-22 with Claude Code 2.1.355. Ids, folders, thinking and fields that the
driver does not read were changed or removed. There is no recorded rate limit: that test has a made-up
line in the documented format.

- `codex/producer.jsonl`: a producer turn that calls `create_task` and answers.
- `codex/worker.jsonl`: a worker turn with an edit, a shell command that works, one that fails, and
  `create_task`.
- `codex/interrupted.jsonl`: a worker turn that the driver stopped during a shell command.
- `codex/limited.jsonl`: a turn that the usage limit ended.

These are what the real `codex app-server` 0.179.0 printed on 2026-12-22, with a local fake model that
gave the answers and the limit. Ids, folders and fields that the driver does not read were changed or
removed.
