#!/usr/bin/env python3
"""Combine the A3 shards' outcomes.json into mutants_summary_png_a3.json (union, per A3)."""
import json, pathlib, collections
ROOT = pathlib.Path(__file__).resolve().parent.parent
ev = ROOT / "evidence" / "stb_image"
N = 3; REGISTERED = 1212
S = {"CaughtMutant": "caught", "MissedMutant": "missed", "Unviable": "unviable", "Timeout": "timeout"}
tot = collections.Counter(); files = collections.defaultdict(collections.Counter)
by_fn = {}; surv = []; touts = []; names = set(); shard_counts = []
for k in range(N):
    o = json.loads((ev / f"mutants_run_png_a3_s{k}of{N}/mutants.out/outcomes.json").read_text())
    n = 0
    for x in o["outcomes"]:
        sc = x["scenario"]
        if sc == "Baseline": continue
        m = sc["Mutant"]; s = S[x["summary"]]; n += 1
        tot[s] += 1; files[m["file"]][s] += 1
        fn = (m.get("function") or {}).get("function_name", "?")
        by_fn.setdefault(fn, collections.Counter())[s] += 1
        loc = f"{m['file']}:{m['span']['start']['line']}:{m['span']['start']['column']}"
        names.add((m["file"], m["span"]["start"]["line"], m["span"]["start"]["column"], m["name"]))
        if s == "missed": surv.append({"loc": loc, "name": m["name"], "shard": k})
        if s == "timeout": touts.append({"loc": loc, "name": m["name"], "shard": k})
    shard_counts.append(n)
c, mi, t, u = tot["caught"], tot["missed"], tot["timeout"], tot["unviable"]
def sc3(c, mi, t): return ((c + t) / max(1, c + t + mi), c / max(1, c + mi), c / max(1, c + t + mi))
a, b, d = sc3(c, mi, t)
perfile = {f: {**dict(v), "score": (v["caught"] + v["timeout"]) / max(1, v["caught"] + v["timeout"] + v["missed"])} for f, v in sorted(files.items())}
out = {"caught": c, "missed": mi, "unviable": u, "timeout": t, "total": sum(shard_counts), "registered_list_count": REGISTERED,
       "shard_counts": shard_counts, "unique_mutants": len(names),
       "score": a, "score_excl_timeouts": b, "score_timeouts_missed": d,
       "score_definition": "(caught + timeout) / (caught + timeout + missed); unviable excluded",
       "per_file": perfile, "by_function": {k: {s: v[s] for s in ("caught","missed","unviable","timeout")} for k, v in by_fn.items()},
       "survivors": surv, "timeouts": touts, "partial": None}
(ev / "mutants_summary_png_a3.json").write_text(json.dumps(out, indent=1))
print(json.dumps({k: out[k] for k in ("caught","missed","unviable","timeout","total","unique_mutants","score","score_excl_timeouts","score_timeouts_missed")}, indent=1))
for f, v in perfile.items(): print(f, dict(v))
