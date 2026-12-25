"""A stand-in for `jamgoblin-mcp`: it has only `record_review`, and writes the answer to a file."""

import json
import sys

FINDING = {
    "type": "object",
    "required": ["weight", "text"],
    "properties": {
        "weight": {"type": "string", "enum": ["must", "could"]},
        "text": {"type": "string", "description": "What goes wrong, where, and how you know it"},
    },
}
TOOL = {
    "name": "record_review",
    "description": "Records your review. Call it one time, at the end. No findings is an empty list.",
    "inputSchema": {
        "type": "object",
        "required": ["findings", "not_checked"],
        "properties": {
            "findings": {"type": "array", "items": FINDING},
            "not_checked": {"type": "string", "description": "What you did not look at"},
        },
    },
}


def answer(method, params):
    if method == "initialize":
        return {
            "protocolVersion": params["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "jg", "version": "0"},
        }
    if method == "tools/list":
        return {"tools": [TOOL]}
    if method == "tools/call":
        with open(sys.argv[1], "w") as file:
            json.dump(params["arguments"], file, indent=2)
        return {"content": [{"type": "text", "text": "The review is recorded."}]}
    return {}


for line in sys.stdin:
    message = json.loads(line)
    if "id" in message:
        result = answer(message["method"], message.get("params", {}))
        print(json.dumps({"jsonrpc": "2.0", "id": message["id"], "result": result}), flush=True)
