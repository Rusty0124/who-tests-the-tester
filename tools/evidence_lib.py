#!/usr/bin/env python3
"""Evidence readers and revision tracking for tools/report.py.

Nothing here writes files. `python3 -I tools/evidence_lib.py upstream` prints the upstream-test summary
recomputed from upstream_{c,shim}_cases.tsv (upstream_summary.json is protected evidence and is not rewritten)."""
import collections, datetime, json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
T = "stb_image"
EV = ROOT / "evidence" / T
TGT = ROOT / "targets" / T


def rd(p, default=None):
    p = pathlib.Path(p)
    return p.read_text(errors="replace") if p.exists() else default


def rel(p):
    p = pathlib.Path(p)
    return str(p.relative_to(ROOT)) if p.is_absolute() else str(p)


# ------------------------------------------------------------------ JSON lines
def read_jsonl(p):
    """(rows, stats). No line is dropped silently: every non-blank physical line ends up in exactly one of
    strict / lenient (raw control characters inside a string) / joined (one record split over several
    physical lines by a raw newline inside a string) / unparseable, and stats counts each."""
    t = rd(p)
    st = collections.Counter(lines=0, strict=0, lenient=0, joined_records=0, joined_lines=0, unparseable=0)
    if t is None:
        return [], None
    lines = t.split("\n")   # not splitlines(): that also splits on \x0b, \x1c, \x85, ... inside strings
    rows, i = [], 0
    while i < len(lines):
        l = lines[i]
        i += 1
        if not l.strip():
            continue
        st["lines"] += 1
        try:
            r = json.loads(l)
            if isinstance(r, dict):
                rows.append(r); st["strict"] += 1; continue
        except ValueError:
            pass
        try:
            r = json.loads(l, strict=False)
            if isinstance(r, dict):
                rows.append(r); st["lenient"] += 1; continue
        except ValueError:
            pass
        rec, k = None, 0
        for k in (1, 2, 3):
            if i - 1 + k >= len(lines):
                break
            try:
                rec = json.loads("\n".join(lines[i - 1:i + k]), strict=False)
                break
            except ValueError:
                continue
        if isinstance(rec, dict):
            rows.append(rec)
            st["joined_records"] += 1; st["joined_lines"] += k + 1; st["lines"] += k
            i += k
            continue
        st["unparseable"] += 1   # includes a line that is valid JSON but not an object (a record fragment)
    return rows, dict(st)


# ------------------------------------------------------------------ upstream tests
def _family(path):
    # A run may record an absolute path from a different checkout; keep the repo-relative tail.
    s = str(path).replace("\\", "/")
    i = s.find("targets/")
    if i >= 0:
        s = s[i:]
    p = pathlib.Path(s)
    if not p.is_absolute():
        p = ROOT / p
    try:
        h = p.read_bytes()[:8]
    except OSError:
        return "unknown"
    if h.startswith(b"\x89PNG\r\n\x1a\n"): return "png"
    if h.startswith(b"\xff\xd8"): return "jpeg"
    if h.startswith(b"GIF8"): return "gif"
    if h.startswith(b"BM"): return "bmp"
    if h.startswith(b"8BPS"): return "psd"
    if h.startswith(b"#?"): return "hdr"
    if h.startswith(b"\x53\x80\xf6\x34"): return "pic"
    if h[:2] in (b"P5", b"P6"): return "pnm"
    return "tga" if p.suffix.lower() == ".tga" else "unknown"


def family(path):
    """Image family of a recorded case path. Shared by upstream_summary.py and this module, so both
    apply the same targets/-tail mapping to a path recorded in another checkout."""
    return _family(path)


def _cases(impl):
    d, bad = {}, 0
    p = EV / "a8b_upstream_r2" / f"upstream_{impl}_cases.tsv"
    if not p.exists(): p = EV / f"upstream_{impl}_cases.tsv"
    for l in (rd(p, "") or "").splitlines():
        a = l.split("\t")
        if len(a) == 3: d[(a[0], a[1])] = a[2]
        elif l.strip(): bad += 1
    return d, bad


def upstream_summary(translated):
    """Same classification as tools/upstream_summary.py, computed from the case files in memory.
    A C-passing case of a translated format must pass on the shim; untranslated formats are 'unsupported'."""
    c, bad_c = _cases("c")
    s, bad_s = _cases("shim")
    if not c:
        return None
    progs = collections.OrderedDict()
    for (prog, case), res in c.items():
        e = progs.setdefault(prog, collections.Counter())
        e["cases"] += 1
        if res != "PASS":
            e["c_fail"] += 1; continue
        e["c_pass"] += 1
        fam = _family(case) if prog != "png_regress" else "png"
        if fam not in translated: e["unsupported"] += 1
        elif s.get((prog, case)) == "PASS": e["shim_pass"] += 1
        else: e["shim_fail"] += 1
        e["missing_on_shim"] += (prog, case) not in s
    meta = (json.loads(rd(EV / "upstream_c.json", "{}") or "{}").get("programs") or {})
    out = {"programs": {}, "totals": collections.Counter(), "malformed_lines": {"c": bad_c, "shim": bad_s},
           "translated": sorted(translated)}
    for k in list(meta) + [p for p in progs if p not in meta]:
        e = progs.get(k, collections.Counter())
        out["programs"][k] = {"cases": e["cases"], "c_pass": e["c_pass"], "c_fail": e["c_fail"], "shim_pass": e["shim_pass"],
                              "unsupported_not_translated": e["unsupported"], "shim_fail": e["shim_fail"],
                              "note": (meta.get(k) or {}).get("note", "not in upstream_c.json")}
        for kk in ("cases", "c_pass", "shim_pass", "unsupported", "shim_fail", "missing_on_shim"):
            out["totals"][kk] += e[kk]
    out["totals"] = dict(out["totals"])
    return out


# ------------------------------------------------------------------ cargo-mutants runs, by (file, function)
A3_GLOB = "mutants_run_png_a3_s*of*"
A6_GLOB = "mutants_run_a6"
SUMMARY = {"CaughtMutant": "caught", "MissedMutant": "missed", "Unviable": "unviable", "Timeout": "timeout"}


def _norm_type(t):
    t = t.strip()
    while True:
        u = re.sub(r"<[^<>]*>", "", t)
        if u == t: return t.replace(" ", "")
        t = u


def fn_key(qualname):
    """(impl type, trait, fn) from cargo-mutants' function_name or from report.py's own impl tracking.
    'Ctx<'a>::get8' -> ('Ctx', None, 'get8'); '<impl Sample for u16>::lum' -> ('u16', 'Sample', 'lum')."""
    m = re.match(r"^<impl (.+?) for (.+)>::(\w+)$", qualname)
    if m: return (_norm_type(m.group(2)), _norm_type(m.group(1)), m.group(3))
    if "::" in qualname:
        ty, f = qualname.rsplit("::", 1)
        return (_norm_type(ty), None, f)
    return (None, None, qualname)


def mutant_outcomes(glob):
    """Mutant outcomes of the runs matching `glob`, read from each run's outcomes.json (never mutants_summary.json).
    Returns {by_fn: {(file basename, fn_key): Counter}, files: set of mutated files, totals, unattributed, shards}."""
    by_fn = collections.defaultdict(collections.Counter)
    files, tot, unattr, shards = set(), collections.Counter(), collections.Counter(), []
    for d in sorted(EV.glob(glob)):
        f = d / "mutants.out" / "outcomes.json"
        if not d.is_dir() or not f.exists(): continue
        shards.append(rel(f))
        for x in json.loads(f.read_text())["outcomes"]:
            sc = x["scenario"]
            if sc == "Baseline": continue
            m = sc["Mutant"]
            s = SUMMARY[x["summary"]]
            tot[s] += 1
            fname = pathlib.Path(m["file"]).name
            files.add(fname)
            qn = (m.get("function") or {}).get("function_name")
            if not qn:
                unattr[s] += 1; continue
            by_fn[(fname, fn_key(qn))][s] += 1
    return {"by_fn": by_fn, "files": files, "totals": tot, "unattributed": unattr, "shards": shards}


def a3_outcomes():
    return mutant_outcomes(A3_GLOB)


def mutation_scores(t):
    """The three treatments of BENCHMARK.md criterion 5 / A3, from outcome totals."""
    c, m, to = t["caught"], t["missed"], t["timeout"]
    return {"caught": (c + to) / (c + to + m) if c + to + m else None, "excluded": c / (c + m) if c + m else None,
            "missed": c / (c + to + m) if c + to + m else None}


# ------------------------------------------------------------------ libFuzzer logs (same parsing as tools/fuzz_summary.py)
def fuzz_log(path):
    """minutes (start/end lines written by tools/fuzz.sh), execs, the last fork-mode oom/timeout/crash status line,
    divergence messages, sanitizer/panic markers and this run's artifact count. None if the file does not exist."""
    t = rd(path)
    if t is None:
        return None
    start = re.search(r"^start (\S+) minutes=(\d+)", t, re.M)
    end = re.search(r"^end (\S+)", t, re.M)
    mins = ((datetime.datetime.fromisoformat(end.group(1)) - datetime.datetime.fromisoformat(start.group(1))).total_seconds() / 60
            if start and end else 0)
    execs = [int(x) for x in re.findall(r"stat::number_of_executed_units:\s+(\d+)", t)]
    execs += [int(x) for x in re.findall(r"^Done (\d+) runs", t, re.M)] + [int(x) for x in re.findall(r"^#(\d+):", t, re.M)]
    st = re.findall(r"oom/timeout/crash: (\d+)/(\d+)/(\d+)", t)
    oom, tmo, cr = (int(x) for x in st[-1]) if st else (0, 0, 0)
    art = re.findall(r"^artifacts: (\d+)", t, re.M)
    div = len(re.findall(r"DIVERGENCE", t))
    markers = len(re.findall(r"^(?:==\d+==ERROR|SUMMARY: |.*panicked at)", t, re.M))
    return {"minutes": mins, "execs": max(execs + [0]), "crashes": cr + div, "oom": oom, "timeouts": tmo,
            "coverage_edges": max([int(x) for x in re.findall(r"cov: (\d+)", t)] + [0]), "artifacts": int(art[-1]) if art else 0,
            "divergence_messages": div, "crash_markers": markers, "start": start.group(1) if start else None}


# ------------------------------------------------------------------ revision tracking
CODE = {k: [f"targets/{T}/{k}"] for k in ("core", "shim", "harness", "fuzz", "bench")}
CODE["oracle"] = [f"targets/{T}/oracle", f"targets/{T}/build_worker.sh", f"targets/{T}/build_oracles.sh"]   # the C reference builds
CODE["sse2"] = [f"targets/{T}/oracle", f"targets/{T}/upstream"]   # sse2_magnitude.sh compiles the upstream C itself; it does not use build_worker.sh


def git(*args):
    r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else None


def stamp():
    t = (rd(EV / "stamp.txt", "") or "").splitlines()
    if not t: return None
    return {"sha": t[0].strip(), "dirty": [l for l in t[1:-1] if l.strip()], "time": t[-1].strip() if len(t) > 1 else "?"}


def head():
    return {"sha": git("rev-parse", "HEAD") or "?", "dirty": [l for l in (git("status", "--porcelain", "--untracked-files=no") or "").splitlines() if l.strip()]}


def commit_of(sha):
    """Full hash if `sha` names a commit in this repository, else None (a recorded revision is checked, not trusted)."""
    return git("rev-parse", "--verify", "--quiet", f"{sha}^{{commit}}") if sha else None


def run_stamp(path):
    """Key/value pairs of the run stamp next to an evidence file.

    Current runs write <file name>.stamp.txt (e.g. jpeg_gen1m_a13b.jsonl.stamp.txt) in key: value
    form; older runs wrote <stem>.stamp.txt in key=value form. Both are read.
    """
    p = pathlib.Path(path)
    for cand in (p.with_name(p.name + ".stamp.txt"), p.with_name(p.name.split(".")[0] + ".stamp.txt")):
        t = rd(cand)
        if not t:
            continue
        out = {}
        for l in t.splitlines():
            if ":" in l:
                k, v = l.split(":", 1)
                if k.strip() and " " not in k.strip():
                    out[k.strip()] = v.strip()
                    continue
            if "=" in l:
                k, v = l.split("=", 1)
                out[k.strip()] = v.strip()
        return out
    return None


def _short(c):
    return (git("log", "-1", "--format=%h %ad", "--date=format:%Y-%m-%d %H:%M", c) or c[:7]) if c else "?"


def revision_of(path, run_start=None):
    """Where the revision of one evidence file comes from, using documented evidence only.

    Run stamp (written at run time, records the commit) -> stamp.txt (records the tree the freeze was taken
    from, not a per-file revision). Nothing here reads git history: a git archive must produce the same page
    as a checkout, so a file without its own run stamp is UNKNOWN, never CURRENT.
    """
    rp = rel(path)
    if not (ROOT / rp).exists():
        return {"rev": None, "method": "missing", "detail": "file does not exist"}
    rs = run_stamp(ROOT / rp)
    if rs and rs.get("commit"):
        return {"rev": rs["commit"], "method": "run stamp",
                "detail": f"run stamp records commit {rs['commit'][:12]}, run {rs.get('date', '?')}; "
                          "the tree state at run time is not recorded"}
    if rs:
        bits = [f"sbdiff sha256 {rs['sbdiff_sha256'][:12]}"] if rs.get("sbdiff_sha256") else []
        if rs.get("oracle"):
            bits.append("oracle " + rs["oracle"])
        return {"rev": None, "method": "run stamp",
                "detail": "run stamp present (" + (", ".join(bits) or "no commit recorded") + "); "
                          "no commit recorded, so the revision is unknown"}
    st = stamp()
    if st:
        return {"rev": None, "method": "stamp.txt",
                "detail": f"stamp.txt records the tree at {st['sha'][:7]} ({st['time']}), not the freeze commit c1f6472 "
                          "and not this file's revision; the file has no run stamp sidecar, so its revision is unknown"}
    return {"rev": None, "method": "none", "detail": "no run stamp and no stamp.txt: revision unknown"}


PROV_SNAPSHOT = EV / "provenance.json"
_SNAP = None


def _snapshot():
    """Committed provenance snapshot, used when the tree has no git metadata (a git archive)."""
    global _SNAP
    if _SNAP is None:
        try:
            _SNAP = json.loads(PROV_SNAPSHOT.read_text())
        except Exception:
            _SNAP = {}
    return _SNAP


def _have_git():
    return git("rev-parse", "--git-dir") is not None


def provenance(path, scope, run_start=None):
    r = revision_of(path, run_start)
    sd = [l for l in r.get("stamp_dirty", []) if any(p in l for s in scope for p in CODE[s])]
    if sd:
        status = "STALE"
    elif r["rev"] and r.get("freeze_match"):
        status = "CURRENT"
    else:
        status = "UNKNOWN"
    return {**r, "file": rel(path), "scope": list(scope), "commits": [], "dirty": [], "stamp_dirty_in_scope": sd, "status": status}


def hand_written(path):
    rp = rel(path)
    exists = (ROOT / rp).exists()
    return {"file": rp, "rev": None, "method": "hand-written",
            "detail": "text written by hand, not computed" if exists else "missing",
            "scope": [], "commits": [], "dirty": [], "stamp_dirty_in_scope": [], "status": "HAND-WRITTEN"}


if __name__ == "__main__":
    if sys.argv[1:] == ["upstream"]:
        tr = set((TGT / "translated_families.txt").read_text().split())
        print(json.dumps(upstream_summary(tr), indent=1))
    else:
        print(__doc__)
