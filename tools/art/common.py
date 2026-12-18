"""What the art tools share: keys, models.toml, the spend cap and the sidecar.

A key comes from the environment, else from `.env` at the repository root. A tool never prints a key and
never writes one to a file.
"""

import hashlib
import json
import os
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tools/art/out"
SPEND = OUT / "spend.json"
CAPS = {"6b": 10.0, "6c": 40.0, "6d": 100.0}


def key(name: str) -> str:
    if value := os.environ.get(name):
        return value
    env = ROOT / ".env"
    if env.exists():
        for line in env.read_text().splitlines():
            line = line.strip().removeprefix("export ")
            if line.startswith(name + "="):
                return line.split("=", 1)[1].strip().strip("'\"")
    raise SystemExit(f"{name} is not set: export it, or put it in .env")


def models() -> dict:
    return tomllib.loads((ROOT / "tools/art/models.toml").read_text())


def rel(path: Path) -> str:
    return str(path.resolve().relative_to(ROOT))


def spend_check(step: str, price: float, cap: float | None) -> None:
    """Refuses a call that would take the step past its cap. A new cap given with --cap is recorded."""
    spend = json.loads(SPEND.read_text()) if SPEND.exists() else {}
    entry = spend.setdefault(step, {"total_usd": 0.0, "cap_usd": CAPS[step], "calls": []})
    if cap is not None:
        entry["cap_usd"] = cap
    OUT.mkdir(parents=True, exist_ok=True)
    SPEND.write_text(json.dumps(spend, indent=2) + "\n")
    if entry["total_usd"] + price > entry["cap_usd"]:
        raise SystemExit(
            f"step {step}: ${entry['total_usd']:.2f} spent, this call costs about ${price:.2f}, "
            f"the cap is ${entry['cap_usd']:.2f}. The owner decides: pass --cap to raise it."
        )


def spend_add(step: str, cost: float, what: str) -> float:
    spend = json.loads(SPEND.read_text())
    entry = spend[step]
    entry["total_usd"] = round(entry["total_usd"] + cost, 4)
    entry["calls"].append({"what": what, "cost_usd": cost, "at": now()})
    SPEND.write_text(json.dumps(spend, indent=2) + "\n")
    return entry["total_usd"]


def now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sidecar(file: Path, provider: str, model: str, prompt: str, *, cost: float | None = None,
            sources: list[Path] = (), seed: str | None = None) -> None:
    """Writes `<file>.json` in the Sidecar format of jg-domain (design file 19)."""
    meta = {"provider": provider, "model": model, "prompt": prompt}
    if cost is not None:
        meta["cost"] = f"{cost:.4f}"
    meta["created"] = now()
    if sources:
        meta["sources"] = [rel(source) for source in sources]
    if seed is not None:
        meta["seed"] = seed
    meta["content_hash"] = hashlib.sha256(file.read_bytes()).hexdigest()
    file.with_name(file.name + ".json").write_text(json.dumps(meta, indent=2) + "\n")
