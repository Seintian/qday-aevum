#!/usr/bin/env python3
"""Stop hook: reminds the agent once if Rust files changed without updated docs."""

import json
import subprocess
import sys


def main() -> None:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print(json.dumps({"decision": "allow"}))
        return

    # Prevent infinite continuation loops
    if payload.get("continuationActive", False):
        print(json.dumps({"decision": "allow"}))
        return

    if payload.get("terminationReason") != "NO_TOOL_CALL":
        print(json.dumps({"decision": "allow"}))
        return

    cwd = payload.get("cwd", ".")
    try:
        res = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=cwd,
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
    except Exception:
        print(json.dumps({"decision": "allow"}))
        return

    lines = [line.strip() for line in res.stdout.splitlines() if line.strip()]
    rs_changed = any(line.endswith(".rs") for line in lines)
    docs_changed = any(line.endswith(".md") for line in lines)

    if rs_changed and not docs_changed:
        print(
            json.dumps(
                {
                    "decision": "continue",
                    "reason": (
                        "Rust source files were modified without accompanying documentation updates. "
                        "Verify Rustdoc and update docs/ or README.md, and run ./scripts/check-all.sh."
                    ),
                }
            )
        )
        return

    print(json.dumps({"decision": "allow"}))


if __name__ == "__main__":
    main()
