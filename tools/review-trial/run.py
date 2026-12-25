"""The trial of the second opinion (M3 plan, step 1).

`run.py <work> [change ..]`: a real Claude Code reviews each change of the demo game, as the service will
let it: the game's folder is read-only, and its only `jg` tool is `record_review`. macOS only. It uses the
login of the user for one session for each change. The results go to `<work>/reviews/`.

<work> holds `game/` (the template of commit df89374 in its own git, on `main`), `cargo/`,
and `rustup`, a link to a toolchain. Each change is a patch in `changes/`, with its task in `tasks/`.
"""

import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROCESS = HERE.parents[1] / "templates/process"
WORK = Path(sys.argv[1]).resolve()
GAME = WORK / "game"
OUT = WORK / "reviews"
LIMIT = 600
CARD = """name = "Drop Dodge"
you_are = "A small round hero"
you_do = "Drag to move away from what falls"
you_win = "Each enemy that passes is a point. A touch ends the run"
it_feels = "Quick and simple"
you_play_it = "Upright, with one finger"
"""


def git(*args):
    who = ["-c", "user.name=trial", "-c", "user.email=trial@example.com"]
    subprocess.run(["git", *who, *args], cwd=GAME, check=True, capture_output=True)


def start(name):
    """The branch of the task. No name in the git of the game tells the reviewer what to expect."""
    git("checkout", "-q", "-f", "main")
    git("checkout", "-q", "-B", "task/0007")
    git("apply", str(HERE / "changes" / f"{name}.patch"))
    git("add", "-A")
    git("commit", "-qm", "Save the work")


def environment(temp):
    # A session of Claude Code around this script, a key or a Rust setting must not change the run.
    drop = ("CARGO", "RUST", "ANTHROPIC", "CLAUDE")
    env = {k: v for k, v in os.environ.items() if not k.startswith(drop) or k == "CLAUDE_CONFIG_DIR"}
    return env | {
        "PATH": f"{WORK}/cargo/bin:{env['PATH']}",
        "RUSTUP_HOME": str((WORK / "rustup").resolve()),
        "CARGO_HOME": f"{WORK}/cargo",
        "CARGO_TARGET_DIR": f"{WORK}/build",
        "CARGO_TERM_COLOR": "never",
        "BEVY_ASSET_ROOT": f"{GAME}/game",
        "TMPDIR": str(temp),
        "CLAUDE_CODE_TMPDIR": str(temp),
        "DISABLE_AUTOUPDATER": "1",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        "CLAUDE_CODE_DISABLE_CLAUDE_MDS": "1",
        "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1",
        "BASH_DEFAULT_TIMEOUT_MS": "300000",
    }


def sandbox(temp):
    writable = [temp, WORK / "build", WORK / "cargo/registry", Path.home() / "Library/Keychains"]
    allow = "".join(f'(allow file-write* (subpath "{path}"))\n' for path in writable)
    return (
        "(version 1)\n(allow default)\n(deny file-write*)\n"
        f'(allow file-write* (literal "/dev/null"))\n{allow}'
        "(deny signal)\n(allow signal (target same-sandbox))\n"
    )


def review(name):
    start(name)
    temp = Path(tempfile.mkdtemp(prefix="review-", dir=WORK)).resolve()
    env = environment(temp)
    # The worker's build is warm when a review begins.
    build = ["cargo", "build", "-q", "--locked", "--features", "dev_tools"]
    subprocess.run(build, cwd=GAME / "game", env=env, check=True)

    answer = temp / "answer.json"
    task = (HERE / "tasks" / f"{name}.md").read_text()
    rules = ["roles/reviewer.md", "rules/work.md", "rules/code.md", "bevy/0.20/rules.md"]
    texts = [(PROCESS / rule).read_text() for rule in rules]
    instructions = temp / "instructions.md"
    instructions.write_text("\n".join([*texts, "# The game\n", CARD, "# The task\n", task]))
    server = {"type": "stdio", "command": sys.executable, "args": [str(HERE / "jg.py"), str(answer)]}
    (temp / "mcp.json").write_text(json.dumps({"mcpServers": {"jg": server}}))
    command = [
        "/usr/bin/sandbox-exec", "-p", sandbox(temp),
        "claude", "-p", "--output-format", "stream-json", "--verbose",
        "--effort", "high", "--setting-sources=", "--strict-mcp-config", "--disable-slash-commands",
        "--no-session-persistence", "--mcp-config", str(temp / "mcp.json"),
        "--permission-mode", "bypassPermissions", "--tools", "Read,Glob,Grep,Bash",
        "--append-system-prompt-file", str(instructions),
    ]  # fmt: skip
    log = OUT / f"{name}.jsonl"
    started = time.monotonic()
    with log.open("w") as out:
        try:
            prompt = "Review the task at the end of your instructions."
            subprocess.run(command, input=prompt, text=True, cwd=GAME, env=env, stdout=out, timeout=LIMIT)
        except subprocess.TimeoutExpired:
            pass
    seconds = round(time.monotonic() - started)
    lines = [json.loads(line) for line in log.read_text().splitlines() if line.startswith("{")]
    models = {line["model"] for line in lines if line.get("subtype") == "init"}
    usage = next((line["usage"] for line in lines if line["type"] == "result"), {})
    read = sum(usage.get(k, 0) for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
    dirty = subprocess.run(["git", "status", "--short"], cwd=GAME, capture_output=True, text=True).stdout
    said = json.loads(answer.read_text()) if answer.exists() else None
    result = {
        "change": name, "seconds": seconds, "model": sorted(models), "read": read,
        "written": usage.get("output_tokens", 0), "wrote_files": dirty, "review": said,
    }  # fmt: skip
    (OUT / f"{name}.json").write_text(json.dumps(result, indent=2))
    return result


OUT.mkdir(exist_ok=True)
changes = sys.argv[2:] or sorted(task.stem for task in (HERE / "tasks").glob("*.md"))
results = []
for change in changes:
    results.append(review(change))
    said = results[-1]["review"]
    print(f"\n== {change}: {results[-1]['seconds']} s, {results[-1]['written']} tokens written")
    for finding in said["findings"] if said else [{"weight": "none", "text": "no review"}]:
        print(f"  {finding['weight']}: {finding['text']}", flush=True)
print(f"\nmedian {statistics.median(r['seconds'] for r in results)} s")
