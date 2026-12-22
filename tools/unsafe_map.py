#!/usr/bin/env python3
"""Unsafe map for shim crates. `unsafe_map.py DIR` -> JSON; `--check DIR` prints violations (empty = ok)."""
import json, re, sys, pathlib

def scan(d):
    items = []
    for p in sorted(pathlib.Path(d).rglob("*.rs")):
        lines = p.read_text().splitlines()
        for i, l in enumerate(lines):
            code = l.split("//")[0]
            if re.search(r"\bunsafe\b", code):
                kind = "fn" if re.search(r"unsafe\s+(extern\s+\"C\"\s+)?fn", code) else \
                       "impl" if re.search(r"unsafe\s+impl", code) else \
                       "extern" if re.search(r"unsafe\s+extern", code) else "block"
                # span of block: count lines until braces balance
                depth = 0; end = i; started = False
                for j in range(i, min(len(lines), i + 200)):
                    for ch in lines[j].split("//")[0]:
                        if ch == "{": depth += 1; started = True
                        elif ch == "}": depth -= 1
                    end = j
                    if started and depth <= 0: break
                    if not started and lines[j].rstrip().endswith(";"): break
                window = " ".join(lines[max(0, i - 4):i + 1])
                m = re.search(r"SAFETY:\s*(.*)", " ".join(lines[max(0, i - 4):i + 2]))
                items.append({"file": str(p), "line": i + 1, "kind": kind, "lines": end - i + 1,
                              "safety": (m.group(1).strip() if m else None)})
    return items

if __name__ == "__main__":
    if sys.argv[1] == "--check":
        bad = [f"{x['file']}:{x['line']} unsafe {x['kind']} without // SAFETY:" for x in scan(sys.argv[2])
               if x["safety"] is None and x["kind"] in ("block", "impl")]
        print("\n".join(bad))
    else:
        print(json.dumps(scan(sys.argv[1]), indent=1))
