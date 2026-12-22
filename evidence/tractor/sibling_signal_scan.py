#!/usr/bin/env python3
"""Scan run-1 vectors with a negative exit code: 20 runs per variant under T1 ./driver."""
import collections, json, pathlib, sys, tempfile
sys.path.insert(0, "tools/tractor")
import run2

OLD = pathlib.Path("evidence/tractor/raw_37960ee08a7c644ee66e29855eca33903f702e67.jsonl")
OUT = pathlib.Path("evidence/tractor")
rows = [json.loads(l) for l in OLD.read_text().splitlines() if l.strip()]
cand = []
for r in rows:
    rcs = [v.get("rc") for v in (r.get("runs") or {}).values()]
    if any(isinstance(x, int) and x < 0 for x in rcs):
        cand.append(r)
work = pathlib.Path(tempfile.mkdtemp(prefix="sibling-"))
shim = run2.build_shim(work)
out = []
builds = {}
for rec in cand:
    bat, name = rec["program"].split("/", 1)
    case = run2.CORPUS / "Public-Tests" / bat / name
    key = (bat, name)
    if key not in builds:
        oka, erra, ba, _ = run2.build(case, "zero", work, [])
        okb, errb, bb, _ = run2.build(case, "pattern", work, [])
        builds[key] = (oka, okb, ba if oka else None, bb if okb else None, erra or errb)
    oka, okb, ba, bb, err = builds[key]
    if not oka or not okb:
        out.append({"program": rec["program"], "vector": rec["vector"], "status": "build_failed",
                    "error": err[-500:]})
        continue
    vec = json.loads(pathlib.Path(rec["vector"]).read_text())
    for variant, fill, binary in (("zero", "zero", ba), ("pattern", "pattern", bb)):
        rs = [run2.run_once(binary, shim, fill, vec) for _ in range(20)]
        for i, r in enumerate(rs, 1):
            out.append({"program": rec["program"], "vector": rec["vector"], "variant": variant,
                        "run": i, "rc": r["rc"], "stdout_sha256": r["stdout_sha"],
                        "stderr_sha256": r["stderr_sha"]})
(OUT / "sibling_signal_scan.jsonl").write_text("\n".join(json.dumps(r) for r in out) + "\n")
lines = ["# Sibling signal scan", "",
         "Vectors from run 1 where any A1/A2/B1/B2 rc was negative; 20 runs per variant under T1 ./driver.", ""]
for rec in cand:
    rs = [r for r in out if r.get("program") == rec["program"] and r.get("vector") == rec["vector"]]
    lines.append("## " + rec["program"] + " / " + pathlib.Path(rec["vector"]).name)
    for variant in ("zero","pattern"):
        vs = [r for r in rs if r.get("variant") == variant]
        cc = collections.Counter(r["rc"] for r in vs)
        distinct = len({(r["rc"], r["stdout_sha256"], r["stderr_sha256"]) for r in vs})
        lines.append("- " + variant + ": rc " + str(dict(cc)) + "; distinct " + str(distinct))
    lines.append("")
(OUT / "sibling_signal_scan.md").write_text("\n".join(lines) + "\n")
print("\n".join(lines))
