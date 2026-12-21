#!/usr/bin/env python3
"""Writes a fixture's run logs and chat logs (event log v0) from its script.toml.

Usage: make_logs.py fixtures/<name>

Standard library only. No network. The output is the same on every run.
"""

import json
import sys
import tomllib
from datetime import datetime, timedelta
from pathlib import Path

# The fields of each kind, in the order of the "Event log v0" table (and of the Rust struct).
FIELDS = {
    "run_started": ["task", "role", "runtime", "runtime_version", "model", "effort", "session"],
    "text_delta": ["text"],
    "message": ["role", "text"],
    "tool_call": ["tool", "summary", "call_id"],
    "tool_result": ["call_id", "ok", "summary"],
    "usage": ["input_tokens", "output_tokens", "cost", "plan_window"],
    "state": ["state", "reason", "decision"],
    "rate_limited": ["until", "source"],
    "ask": ["ask", "ask_kind", "summary", "paths"],
    "ask_answered": ["ask", "answer"],
    "run_ended": ["outcome", "reason"],
    "unknown": ["raw"],
}
RUNTIME = "claude-code"
RUNTIME_VERSION = "2.1.0"


def stamp(at: datetime, sep: str = ":") -> str:
    return at.strftime(f"%Y-%m-%dT%H{sep}%M{sep}%SZ")


class Run:
    def __init__(self, run_id: str):
        self.run_id = run_id
        self.seq = 0

    def line(self, at: datetime, kind: str, fields: dict) -> str:
        extra = set(fields) - set(FIELDS[kind])
        if extra:
            sys.exit(f"run {self.run_id}: {kind} has unknown fields {sorted(extra)}")
        self.seq += 1
        obj = {"v": 0, "ts": stamp(at), "run": self.run_id, "seq": self.seq, "kind": kind}
        obj.update((key, fields[key]) for key in FIELDS[kind] if key in fields)
        return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


def started(task, role: str, model: str, session=None) -> dict:
    fields = {"role": role, "runtime": RUNTIME, "runtime_version": RUNTIME_VERSION, "model": model}
    if task is not None:
        fields["task"] = task
    if session is not None:
        fields["session"] = session
    return fields


def write(path: Path, lines: list[str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f"{line}\n" for line in lines), encoding="utf-8", newline="\n")


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    fixture = Path(sys.argv[1])
    script_path = fixture / "script.toml"
    if not script_path.exists():
        return
    script = tomllib.loads(script_path.read_text(encoding="utf-8"))
    start = datetime.fromisoformat(script["start"].replace("Z", "+00:00"))
    jg = fixture / ".jamgoblin"
    for folder in ("runs", "chat"):
        for old in (jg / folder).glob("*.jsonl"):
            old.unlink()

    for spec in script.get("run", []):
        run = Run(spec["id"])
        events = sorted(spec.get("event", []), key=lambda e: e["at_s"])
        first = start + timedelta(seconds=events[0]["at_s"] if events else 0)
        lines = [run.line(first, "run_started", started(spec.get("task"), spec["role"], spec["model"], spec.get("session")))]
        for event in events:
            fields = {k: v for k, v in event.items() if k not in ("at_s", "kind")}
            lines.append(run.line(start + timedelta(seconds=event["at_s"]), event["kind"], fields))
        write(jg / "runs" / f"{stamp(first, '-')}-{spec['id']}.jsonl", lines)

    for chat in script.get("chat", []):
        turns = sorted(chat["turn"], key=lambda t: t["at_s"])
        last_turn = {turn["run"]: index for index, turn in enumerate(turns)}
        runs: dict[str, Run] = {}
        lines = []
        for index, turn in enumerate(turns):
            at = start + timedelta(seconds=turn["at_s"])
            if turn["run"] not in runs:
                runs[turn["run"]] = Run(turn["run"])
                lines.append(runs[turn["run"]].line(at, "run_started", started(None, "producer", chat["model"])))
            run = runs[turn["run"]]
            lines.append(run.line(at, "message", {"role": turn["role"], "text": turn["text"]}))
            if last_turn[turn["run"]] == index:
                lines.append(run.line(at, "run_ended", {"outcome": "done"}))
        write(jg / "chat" / f"{chat['date']}.jsonl", lines)


if __name__ == "__main__":
    main()
