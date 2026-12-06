#!/usr/bin/env python3
"""PostToolUse hook: scans edited Rust files for forbidden non-idiomatic constructs."""

import json
import pathlib
import re
import sys

FORBIDDEN_PATTERNS = [
    (re.compile(r"\bunsafe\s*\{"), "unsafe block"),
    (re.compile(r"\.unwrap\s*\("), ".unwrap()"),
    (re.compile(r"\.expect\s*\("), ".expect()"),
    (re.compile(r"\bpanic!\s*\("), "panic!()"),
    (re.compile(r"\btodo!\s*\("), "todo!()"),
    (re.compile(r"\bunimplemented!\s*\("), "unimplemented!()"),
]


def main() -> None:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print(json.dumps({}))
        return

    args = payload.get("toolCall", {}).get("args", {})
    path_str = args.get("Path") or args.get("path") or ""
    if not path_str.endswith(".rs"):
        print(json.dumps({}))
        return

    path = pathlib.Path(path_str)
    if not path.is_file():
        print(json.dumps({}))
        return

    text = path.read_text(encoding="utf-8", errors="ignore")
    findings = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if stripped.startswith("//"):
            continue
        for pattern, label in FORBIDDEN_PATTERNS:
            if pattern.search(line):
                findings.append(f"L{lineno}: {label}")

    if findings:
        summary = ", ".join(findings[:8])
        print(
            json.dumps(
                {
                    "overwriteResult": (
                        f"File saved, BUT rust-idiomatic-guard detected forbidden constructs in "
                        f"{path.name}: {summary}. Replace with typed Result/Option handling."
                    )
                }
            )
        )
        return

    print(json.dumps({}))


if __name__ == "__main__":
    main()
