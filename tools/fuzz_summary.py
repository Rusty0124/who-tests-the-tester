#!/usr/bin/env python3
"""Summarises evidence/<t>/fuzz_*.log into fuzz_summary.json (execs, coverage, crashes, minutes)."""
import re, json, sys, pathlib, datetime, glob
ROOT = pathlib.Path(__file__).resolve().parent.parent
t = sys.argv[1]
ev = ROOT / "evidence" / t
# optional: argv[2] = output json name (default fuzz_summary.json), argv[3:] = the log files to use (default: every fuzz_*.log)
outname = sys.argv[2] if len(sys.argv) > 2 else "fuzz_summary.json"
logs = [ev / n for n in sys.argv[3:]] or sorted(ev.glob("fuzz_*.log"))
per = {}
for p in logs:
    if p.name == "fuzz_summary.json": continue
    txt = p.read_text(errors="replace")
    name = p.stem[5:]
    start = re.search(r"^start (\S+) minutes=(\d+)", txt, re.M)
    end = re.search(r"^end (\S+)", txt, re.M)
    mins = None
    if start and end:
        mins = (datetime.datetime.fromisoformat(end.group(1)) - datetime.datetime.fromisoformat(start.group(1))).total_seconds() / 60
    execs = [int(x) for x in re.findall(r"stat::number_of_executed_units:\s+(\d+)", txt)]
    runs = [int(x) for x in re.findall(r"^Done (\d+) runs", txt, re.M)]
    runs += [int(x) for x in re.findall(r"^#(\d+):", txt, re.M)]   # libFuzzer fork-mode status lines (cumulative executions)
    cov = [int(x) for x in re.findall(r"cov: (\d+)", txt)]
    ft = [int(x) for x in re.findall(r"ft: (\d+)", txt)]
    corp = re.findall(r"corp: (\d+)/", txt)
    status_crash = sum(int(x) for x in re.findall(r"oom/timeout/crash: \d+/\d+/(\d+)", txt))
    crashes = len(re.findall(r"^(?:==\d+==ERROR|SUMMARY: |.*panicked at)", txt, re.M))
    arts = []
    div = len(re.findall(r"DIVERGENCE", txt))
    per[name] = {"minutes": mins, "execs": max(execs + runs + [0]), "coverage_edges": max(cov + [0]), "features": max(ft + [0]),
                 "corpus_units": int(corp[-1]) if corp else None, "crash_artifacts": len(arts), "divergence_messages": div, "crash_markers": crashes + status_crash}
GROUP = {"png_p3": "png", "fuzz_jpeg_run2": "jpeg", "fuzz_png": "png", "fuzz_jpeg": "jpeg", "fuzz_gif": "gif", "fuzz_bmp_tga": "bmp+tga", "fuzz_misc": "psd+hdr+pic+pnm"}
groups = {}
for name, v in per.items():
    m = re.findall(r"^artifacts: (\d+)", (ev / f"fuzz_{name}.log").read_text(errors="replace"), re.M)  # ("fuzz_" + stem[5:] == the log name)
    arts = [0] * (int(m[-1]) if m else 0)   # artifacts of THIS run only (crash-/oom-/timeout-/slow-unit files)
    st = re.findall(r"oom/timeout/crash: (\d+)/(\d+)/(\d+)", (ev / f"fuzz_{name}.log").read_text(errors="replace"))
    oom, tmo, cr = (int(x) for x in st[-1]) if st else (0, 0, 0)   # last libFuzzer status line (fork mode: cumulative)
    groups[GROUP.get(name, name)] = {"minutes": v["minutes"] or 0, "execs": v["execs"], "crashes": cr + v["divergence_messages"], "oom": oom, "timeouts": tmo, "coverage_edges": v["coverage_edges"], "target": name, "artifacts": len(arts)}
tot_exec = sum(v["execs"] for v in per.values())
mins = min((v["minutes"] for v in per.values() if v["minutes"] is not None), default=0)
crashes = sum(v["crash_artifacts"] + v["divergence_messages"] + v["crash_markers"] for v in per.values())
(ev / outname).write_text(json.dumps({"groups": groups, "targets": per, "execs": tot_exec, "minutes": mins, "crashes": crashes}, indent=1))
print(json.dumps({"execs": tot_exec, "minutes": mins, "crashes": crashes}))
