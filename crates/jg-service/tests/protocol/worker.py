#!/usr/bin/env python3
"""A fake Claude Code and Codex for the worker tests. It uses the jg tools of its run, as the real one does.

The first line of the prompt and the title of the task say what it does."""

import json
import os
import re
import socket
import struct
import sys

args = sys.argv[1:]
if args == ["--version"]:
    print("2.1.0")
if args == ["--version"] or args[0] == "login":
    sys.exit()
codex = args[0] == "app-server"


def after(flag):
    return args[args.index(flag) + 1]


def say(**line):
    print(json.dumps(line), flush=True)


def end(error=None):
    if codex:
        turn = {"id": "t", "status": "failed", "error": {"message": error}}
        turn = turn if error else {"id": "t", "status": "completed"}
        say(method="turn/completed", params={"threadId": session, "turn": turn})
    elif error:
        say(type="result", usage={}, subtype="success", is_error=True, result=error)
    else:
        say(type="result", usage={}, subtype="success", is_error=False)
    sys.exit()


def exchange(message):
    data = json.dumps(message).encode()
    jg.sendall(struct.pack("<I", len(data)) + data)
    size = struct.unpack("<I", jg.recv(4, socket.MSG_WAITALL))[0]
    return json.loads(jg.recv(size, socket.MSG_WAITALL))


def tool(name, /, **values):
    reply = exchange({"command": {"id": 1, "body": {"jg_call": {"tool": name, "args": values}}}})
    if "ok" not in reply["reply"]["result"]:
        end(json.dumps(reply))


if codex:
    lines = [json.loads(sys.stdin.readline()) for _ in range(3)]
    params = lines[2]["params"]
    servers = params["config"]["mcp_servers"]
    worker = params["sandbox"] != "read-only"
    instructions = params["developerInstructions"]
    old, new = params.get("threadId"), "codex-1"
else:
    with open(after("--mcp-config")) as file:
        servers = json.load(file)["mcpServers"]
    worker = "--append-system-prompt-file" in args
    if worker:
        with open(after("--append-system-prompt-file")) as file:
            instructions = file.read()
    old, new = after("--resume") if "--resume" in args else None, "claude-1"
session = old or new
env = servers["jg"]["env"]
jg = socket.socket(socket.AF_UNIX)
jg.connect(env["JAMGOBLIN_SESSION_SOCKET"])
exchange(
    {
        "hello": {
            "protocol_version": PROTOCOL_VERSION,
            "client_build": "fake",
            "director_token": None,
            "session_token": env["JAMGOBLIN_SESSION_TOKEN"],
        }
    }
)

if session != new:
    sys.exit("this tool does not have the session " + session)
if codex:
    say(id=2, result={"thread": {"id": session, "cliVersion": "2.1.0"}, "model": "fake"})
    prompt = sys.stdin.readline()
    say(method="turn/started", params={"threadId": session, "turn": {"id": "t"}})
else:
    prompt = sys.stdin.readline()
    say(type="system", subtype="init", session_id=session, model="fake", claude_code_version="2.1.0")

if worker and instructions.startswith("# You are a reviewer"):
    title = re.search(r'\ntitle = "(.*)"', instructions.split("# The task")[1])[1]
    found = []
    try:
        with open(os.path.join("game", "stolen.txt"), "w") as file:
            file.write("The reviewer can write in the game")
        found.append({"weight": "must", "text": "The folder is open"})
    except OSError:
        pass
    # The reviewer can write in the build folder.
    seen = os.path.join(os.environ["CARGO_TARGET_DIR"], "seen-" + title)
    first = not os.path.exists(seen)
    with open(seen, "w") as file:
        file.write("yes")
    if title == "Silent":
        end("it has no words")
    if first and title == "Slow":
        sys.stdin.readline()
        end("interrupted")
    if first and title == "Tired":
        window = {"status": "rejected", "resetsAt": 4102444800, "rateLimitType": "five_hour"}
        say(type="rate_limit_event", rate_limit_info=window)
        end("You've hit your limit")
    if title == "Fall":
        found.append({"weight": "must", "text": "The knight falls through the moss"})
        found.append({"weight": "could", "text": "The moss is very green"})
    tool("record_review", findings=found, not_checked="The boss")
    end()

if not worker:
    question = re.search(r"decision (\d{4}), with no options yet", prompt)
    if question:
        tool(
            "propose_decision",
            decision=question[1],
            title="How high?",
            kind="scope",
            context="The worker asks.",
            options=[{"label": word, "description": word} for word in ("High", "Low")],
            recommendation="High",
        )
    if "The card\\n\\nNone yet." in prompt:
        tool(
            "describe_game",
            name="Comet Post" if "comet" in prompt else "Moss Knight",
            you_are="A small one",
            you_do="Tap to jump",
            you_win="You reach the top",
            it_feels="Calm",
            you_play_it="On a phone",
            colours=["#1d1b4c", "#ff8a5c"],
        )
    elif "says\\n\\nMake it" in prompt and "Comet Post" in prompt:
        tool(
            "create_task",
            title="The rocket flies",
            department="code",
            milestone="First playable",
            body="## Goal\n\nIt flies.",
        )
    end()

title = re.search(r'\ntitle = "(.*)"', instructions.split("# Your task")[1])[1]
first = "Do the task" in prompt
text = "fixed"
if first and title == "Ask":
    tool("request_director", kind="question", reason="How high?")
    end()
if first and title == "Wait":
    # The interrupt comes on stdin.
    end("interrupted" if "interrupt" in sys.stdin.readline() else "no interrupt")
if first and title == "Limit":
    # Codex says it. It ends years from now.
    window = {"usedPercent": 100, "windowDurationMins": 300, "resetsAt": 4102444800}
    say(method="account/rateLimits/updated", params={"rateLimits": {"primary": window}})
    error = {"message": "You've hit your limit", "codexErrorInfo": "usageLimitExceeded"}
    say(method="turn/completed", params={"turn": {"id": "t", "status": "failed", "error": error}})
    sys.exit()
if first and title == "Jump":
    text = "broken"
if "falls through the moss" in prompt:
    text = "repaired"
if title == "Ask":
    text = "high" if "High" in prompt else "broken"
with open(os.path.join("game", title.lower() + ".txt"), "w") as file:
    file.write(text)
tool("close_task", summary="It is " + text)
end()
