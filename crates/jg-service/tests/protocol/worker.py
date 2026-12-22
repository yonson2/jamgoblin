#!/usr/bin/env python3
"""A fake Claude Code for the worker tests. It uses the jg tools of its run, as the real one does.

The first line of the prompt and the title of the task say what it does."""

import json
import os
import re
import socket
import struct
import sys

args = sys.argv[1:]
if args == ["--version"]:
    print("2.1.0 (Claude Code)")
    sys.exit()


def after(flag):
    return args[args.index(flag) + 1]


def say(**line):
    print(json.dumps(line), flush=True)


def end(**result):
    say(type="result", usage={}, **{"subtype": "success", "is_error": False, **result})
    sys.exit()


def exchange(message):
    data = json.dumps(message).encode()
    jg.sendall(struct.pack("<I", len(data)) + data)
    size = struct.unpack("<I", jg.recv(4, socket.MSG_WAITALL))[0]
    return json.loads(jg.recv(size, socket.MSG_WAITALL))


def tool(name, **values):
    reply = exchange({"command": {"id": 1, "body": {"jg_call": {"tool": name, "args": values}}}})
    if "ok" not in reply["reply"]["result"]:
        end(is_error=True, result=json.dumps(reply))


with open(after("--mcp-config")) as file:
    env = json.load(file)["mcpServers"]["jg"]["env"]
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

prompt = json.dumps(json.loads(sys.stdin.readline()))
session = after("--resume") if "--resume" in args else "s-1"
say(type="system", subtype="init", session_id=session, model="fake", claude_code_version="2.1.0")

if "--append-system-prompt-file" not in args:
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
    end()

with open(after("--append-system-prompt-file")) as file:
    title = re.search(r'\ntitle = "(.*)"', file.read().split("# Your task")[1])[1]
first = "Do the task" in prompt
text = "fixed"
if first and title == "Ask":
    tool("request_director", kind="question", reason="How high?")
    end()
if first and title == "Wait":
    # The interrupt comes on stdin.
    sys.stdin.readline()
    end(subtype="error_during_execution", is_error=True)
if first and title == "Jump":
    text = "broken"
if title == "Ask":
    text = "high" if "High" in prompt else "broken"
with open(os.path.join("game", title.lower() + ".txt"), "w") as file:
    file.write(text)
tool("close_task", summary="It is " + text)
end()
