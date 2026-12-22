#!/usr/bin/env python3
"""Build evidence/<t>/proofs.json from kani_*.log files. Verdict is read from the log (VERIFICATION:- SUCCESSFUL / FAILED); no verdict => dropped (time box)."""
import json, sys, pathlib, re
ROOT = pathlib.Path(__file__).resolve().parent.parent
t = sys.argv[1]; ev = ROOT / "evidence" / t
meta = json.loads((ROOT / "targets" / t / "proofs" / "claims.json").read_text())
items = []; by_fn = {}
for c in meta:
    f = ev / c["log"]; txt = f.read_text(errors="replace") if f.exists() else ""
    if "VERIFICATION:- SUCCESSFUL" in txt: r = "proved"
    elif "VERIFICATION:- FAILED" in txt: r = "FAILED"
    else: r = "dropped (no verdict within time box)"
    items.append({"name": c["name"], "bound": c["bound"], "result": r, "time": c["time"]})
    for fn in c["functions"]: by_fn[fn] = r
(ev / "proofs.json").write_text(json.dumps({"items": items, "by_function": by_fn,
  "proved": sum(i["result"] == "proved" for i in items), "failed": sum(i["result"] == "FAILED" for i in items),
  "dropped": sum(i["result"].startswith("dropped") for i in items)}, indent=1))
print(json.dumps(items, indent=1))
