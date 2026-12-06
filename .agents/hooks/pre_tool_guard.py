#!/usr/bin/env python3
"""PreToolUse hook: blocks hook-bypassing git commands and enforces SLURM quota safety."""

import json
import re
import sys


def main() -> None:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print(json.dumps({"decision": "allow"}))
        return

    tool_call = payload.get("toolCall", {})
    args = tool_call.get("args", {})
    cmd = str(args.get("CommandLine", ""))

    # Block bypassing pre-commit / commit-msg hooks
    if re.search(r"\bgit\s+commit\b.*--no-verify\b", cmd):
        print(
            json.dumps(
                {
                    "decision": "deny",
                    "reason": "Blocked: --no-verify is forbidden. Fix the root cause so .githooks pass.",
                }
            )
        )
        return

    # Block force push to main/master
    if re.search(r"\bgit\s+push\b.*(--force|-f)\b", cmd):
        print(
            json.dumps(
                {
                    "decision": "ask",
                    "reason": "Force-push detected. Confirm explicitly before rewriting remote history.",
                }
            )
        )
        return

    # Require explicit confirmation & quota reminder for SLURM SSH commands
    if "slurm" in cmd and "quota" not in cmd:
        print(
            json.dumps(
                {
                    "decision": "ask",
                    "reason": (
                        "SLURM command without `quota -v` check. Remember the 21k soft inode limit "
                        "under $HOME and redirect CARGO_TARGET_DIR/CARGO_HOME to scratch/tmp."
                    ),
                }
            )
        )
        return

    print(json.dumps({"decision": "allow"}))


if __name__ == "__main__":
    main()
