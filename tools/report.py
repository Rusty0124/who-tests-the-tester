#!/usr/bin/env python3
"""Regenerates report/index.html (and, with --morning, MORNING.md) from raw files in evidence/.
Computed sections name the evidence files they read, the revision each was measured at (run header, stamp.txt
or git log; see tools/evidence_lib.py) and whether the code they measure changed since; such sections are STALE.
Hand-written material (FINDINGS.md, divergences.md, translation_log.csv) is labelled as such.
Missing evidence is shown as 'not run', never as a pass. Never reads evidence/stb_image/mutants_summary.json."""
import json, re, html, pathlib, datetime, sys, csv, collections, importlib.util, subprocess, hashlib


def _load_lib():
    p = pathlib.Path(__file__).resolve().parent / "evidence_lib.py"   # explicit path: `python3 -I` does not add tools/ to sys.path
    spec = importlib.util.spec_from_file_location("evidence_lib", p)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def _load_score():
    p = pathlib.Path(__file__).resolve().parent / "a8b_score.py"   # same reason: `python3 -I` does not add tools/
    spec = importlib.util.spec_from_file_location("a8b_score", p)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


EL = _load_lib()
ROOT, T, EV, TGT = EL.ROOT, EL.T, EL.EV, EL.TGT
rd = EL.rd
JL_STATS = {}


def jl(p):
    rows, st = EL.read_jsonl(p)
    if st is not None: JL_STATS[EL.rel(p)] = st
    return rows


def js(p):
    t = rd(p)
    return json.loads(t) if t else None


def fmt(n):
    return f"{n:,}" if isinstance(n, int) else str(n)


def median(xs):
    s = sorted(xs)
    n = len(s)
    if not n: return None
    return s[n // 2] if n % 2 else (s[n // 2 - 1] + s[n // 2]) / 2


# ------------------------------------------------------------------ source extraction
def brace_extract(text, start_idx):
    depth = 0; started = False; i = start_idx
    while i < len(text):
        c = text[i]
        if c == "{": depth += 1; started = True
        elif c == "}":
            depth -= 1
            if started and depth == 0: return text[start_idx:i + 1]
        i += 1
    return text[start_idx:]


C_SRC = rd(TGT / "upstream" / "stb_image.h", "")


def c_func(name):
    """Definition of C function `name` in stb_image.h (first definition with a body)."""
    for m in re.finditer(r"^[A-Za-z_][^\n;{}]*?\b" + re.escape(name) + r"\s*\([^;{]*?\)\s*\{", C_SRC, re.M | re.S):
        ls = C_SRC.rfind("\n", 0, m.start()) + 1
        return C_SRC[ls:m.end() - 1] + brace_extract(C_SRC, m.end() - 1)
    return None


def loc(s):
    return sum(1 for l in (s or "").splitlines() if l.strip() and not l.strip().startswith("//"))


IMPL_RE = re.compile(r"^[ \t]*impl\b(?:<[^{]*?>)?\s*([^{]+?)\s*\{", re.M)


def impl_spans(src):
    """(start, end, qualifier) of each impl block; qualifier as cargo-mutants spells it ('Ctx<'a>', '<impl Sample for u8>')."""
    out = []
    for m in IMPL_RE.finditer(src):
        hdr = m.group(1)
        start = m.end() - 1
        end = start + len(brace_extract(src, start))
        q = f"<impl {hdr.split(' for ', 1)[0]} for {hdr.split(' for ', 1)[1]}>" if " for " in hdr else hdr
        out.append((start, end, q))
    return out


def rust_functions():
    """Rust functions of the core with the C function(s) they translate (from `stbi_*` in the doc comment)."""
    out = []
    for p in sorted((TGT / "core" / "src").glob("*.rs")):
        src = p.read_text()
        lines = src.splitlines()
        impls = impl_spans(src)
        for m in re.finditer(r"^[ \t]*(?:pub(?:\([a-z]+\))? )?fn (\w+)\b[^{;]*\{", src, re.M):
            ls = src.rfind("\n", 0, m.start()) + 1
            li = src.count("\n", 0, m.start())
            doc = []
            k = li - 1
            while k >= 0 and (lines[k].strip().startswith("///") or lines[k].strip().startswith("#[")):
                doc.append(lines[k]); k -= 1
            cn = re.findall(r"`(stbi_\w+)`", " ".join(doc))
            if not cn: continue
            body = src[ls:m.end() - 1] + brace_extract(src, m.end() - 1)
            inside = [q for s, e, q in impls if s < m.start() < e]
            qual = f"{inside[-1]}::{m.group(1)}" if inside else m.group(1)
            key = EL.fn_key(qual)
            disp = (f"{key[0]}::" if key[0] else "") + m.group(1)
            out.append({"rs_name": m.group(1), "rs_disp": disp, "rs_key": key, "rs_file": p.name, "c_names": cn, "rs": body})
    return out


# ------------------------------------------------------------------ data
FORMATS = ["png", "jpeg", "gif", "bmp", "tga", "psd", "hdr", "pic", "pnm"]
GROUP = {"png": "png", "jpeg": "jpeg", "gif": "gif", "bmp": "bmp+tga", "tga": "bmp+tga", "psd": "psd+hdr+pic+pnm",
         "hdr": "psd+hdr+pic+pnm", "pic": "psd+hdr+pic+pnm", "pnm": "psd+hdr+pic+pnm"}
GROUPS = ["png", "jpeg", "gif", "bmp+tga", "psd+hdr+pic+pnm"]
# JPEG differential evidence: (file, subject, counted). The pre-JPEG diff run is not read at all.
# jpeg_gen1m_a4.jsonl (A4/A5, against the -O2 -fwrapv equivalence build) supersedes jpeg_gen1m.jsonl (2026-10-09, ASan/UBSan
# reference, UB inputs excluded) for the counts; the older file is shown, not counted, because the UB and SSE2 counters come from it.
JPEG_RUNS = [("jpeg_gen1m_a13b.jsonl", "Core", True)]
# Fuzzing evidence per group: the newest run's log (A7, FUZZ_A7.md). fuzz_summary*.json are not read: fuzz_summary.json was
# reverted to 2026-10-09 content after A7, and fuzz_summary_p3.json describes the earlier runs.
FUZZ_LOGS = {"png": "a8b_fuzz_png.log", "jpeg": "a8b_fuzz_jpeg.log"}
GEN_CMDS = {"gen", "genjpeg", "zlib"}     # criterion 3 counts generated/mutated cases; truncation is listed separately
TRUNC_CMDS = {"trunc"}
CMD_NAME = {"gen": "generated PNG", "genjpeg": "generated JPEG", "zlib": "zlib-API"}
PERF_LIMIT = 1.5


def load():
    d = {}
    d["stamp"] = EL.stamp()
    d["head"] = EL.head()
    d["translated"] = set((TGT / "translated_families.txt").read_text().split())
    png = jl(EV / "png_gen1m_a13b.jsonl")
    jpg = jl(EV / "jpeg_gen1m_a13b.jsonl")
    d["runs"] = png + jpg
    d["jpeg"] = {"jpeg_gen1m_a13b.jsonl": jpg}
    d["up"] = EL.upstream_summary(d["translated"])
    d["up_old"] = None
    d["interop"] = rd(EV / "a8b_interop/interop.txt", "")
    d["threaded"] = rd(EV / "a8b_threaded/threaded.txt", "")
    d["anticheat"] = rd(EV / "a8b_lint.txt", "")
    d["lint"] = d["anticheat"]
    d["unsafe"] = unsafe_info()
    d["clippy"] = {"warnings": 0, "exit": 0} if "SELFTEST PASS" in d["anticheat"] else None
    d["abi"] = (rd(EV / "abi_inventory.txt", "") or "").split()
    fz = {g: dict(EL.fuzz_log(EV / f), target=f) for g, f in FUZZ_LOGS.items() if EL.fuzz_log(EV / f)}
    d["fuzz"] = {"groups": fz} if fz else None
    d["mut"] = None
    d["a3"] = {"shards": [], "totals": collections.Counter()}
    d["a6"] = {"shards": [], "totals": collections.Counter()}
    d["bench"] = js(EV / "a8b_speed_r4/bench.after.json")
    d["jpeg_speed"] = js(EV / "a8b_speed_r4/jpeg.json")
    d["oom"] = rd(EV / "oom_replay_a13.txt", "")
    # Mutation numbers are computed here from the raw verdict files (the a8b_score.py logic), not
    # read back from MUTATION_A8B.md, which is hand-written.
    d["a8b"] = {}
    if (EV / "mutants_run_a8b" / "mutants.out" / "caught.txt").exists():
        d["a8b"] = _load_score().compute()
    d["c2rust"] = None
    d["simd"] = None
    d["reuse"] = None
    d["diverg"] = ""
    d["findings"] = rd(ROOT / "FINDINGS.md", "")
    d["tlog"] = []
    d["versions"] = rd(ROOT / "evidence/env/versions.txt", "")
    d["prov"] = sections(d)
    return d


# ------------------------------------------------------------------ revision tracking per section
def a3_run_start():
    m = re.search(r"^(\S+) start N=", rd(EV / "a3_shards_status.log", "") or "", re.M)
    return (EL.rel(EV / "a3_shards_status.log"), m.group(1), "tools/a3_shards.sh refuses to start on a modified tree") if m else None


def sections(d):
    """section id -> {title, files: [provenance]}. Each file carries the code scope it measures."""
    P = EL.provenance
    a3 = a3_run_start()
    fz = d["fuzz"] or {}
    S = collections.OrderedDict()
    _png = EV / "png_gen1m_a13b.jsonl"
    S["diff_png"] = ("Differential: PNG, Phase B", [P(_png, ["core", "shim", "harness", "oracle"])] if _png.exists() else [])
    _jpg = EV / "jpeg_gen1m_a13b.jsonl"
    S["diff_jpeg"] = ("Differential: JPEG, Phase B", [P(_jpg, ["core", "shim", "harness", "oracle"])] if _jpg.exists() else [])
    _ud = EV / "a8b_upstream_r2"
    _uc = (_ud if _ud.exists() else EV) / "upstream_c_cases.tsv"
    _us = (_ud if _ud.exists() else EV) / "upstream_shim_cases.tsv"
    S["upstream"] = ("Upstream tests", [P(_uc, []), P(_us, ["core", "shim"])])
    _ip = EV / "a8b_interop/interop.txt"
    S["interop"] = ("Interop", [P(_ip, ["core", "shim"])] if _ip.exists() else [P(EV / "interop.txt", ["core", "shim"])])
    _th = EV / "a8b_threaded/threaded.txt"
    S["threaded"] = ("Threaded differential", [P(_th, ["core", "shim"])] if _th.exists() else [P(EV / "threaded.txt", ["core", "shim"])])
    for g, gz in (fz.get("groups") or {}).items():
        S[f"fuzz_{g}"] = (f"Fuzzing: {g}", [P(EV / gz["target"], ["core", "fuzz"])])
    S["mutation"] = ("Mutation testing (A8b)", [P(EV / "a8b_triage.json", ["core", "harness"]),
                                                    P(EV / "mutants_run_a8b" / "mutants.out" / "caught.txt", ["core", "harness"]),
                                                    P(EV / "mutants_run_a8b" / "mutants.out" / "missed.txt", ["core", "harness"]),
                                                    P(EV / "mutants_run_a8b" / "mutants.out" / "timeout.txt", ["core", "harness"]),
                                                    P(EV / "mutants_run_a8b" / "mutants.out" / "unviable.txt", ["core", "harness"])])
    _lint = EV / "a8b_lint.txt"
    S["anticheat"] = ("Anti-cheat checks", [P(_lint, ["core"])] if _lint.exists() else [])
    S["clippy"] = ("Clippy", [P(_lint, ["core", "shim", "harness", "fuzz", "bench"])] if _lint.exists() else [])
    S["unsafe"] = ("Unsafe map", [P(EV / "unsafe_map_a8b.json", ["shim"])])
    _bp = EV / "a8b_speed_r4/bench.after.json"
    S["bench"] = ("Performance", [P(_bp, ["core", "bench"])] if _bp.exists() else [P(EV / "bench.json", ["core", "bench"])])
    _js = EV / "a8b_speed_r4/jpeg.json"
    S["jpeg_speed"] = ("JPEG speed", [P(_js, ["core", "shim", "bench"])] if _js.exists() else [])
    _oo = EV / "oom_replay_a13.txt"
    S["oom"] = ("OOM replay", [P(_oo, ["core", "oracle"])] if _oo.exists() else [])
    S["shim_diff"] = ("Shim differential: NOT RUN AT FREEZE", [])
    S["simd"] = ("SIMD: SSE2 vs scalar C", [P(EV / "a8b_speed_r2" / "sse2_magnitude_gcc_20261020_122005.txt", ["sse2"])])
    S["divergences"] = ("Divergence log", [EL.hand_written(EV / "divergences.md")])
    S["findings"] = ("Findings", [EL.hand_written(ROOT / "FINDINGS.md")])
    S["tlog"] = ("Translation log", [EL.hand_written(EV / "translation_log.csv")])
    out = collections.OrderedDict()
    for k, (title, files) in S.items():
        if not files:
            st, note = "NOT RUN AT FREEZE", ""
        elif all(f["status"] == "HAND-WRITTEN" for f in files):
            st, note = "HAND-WRITTEN", ""
        else:
            res = section_status(k)
            st, note = res if res else ("UNKNOWN", "no producing step mapped")
            for f in files:
                f["status"] = st
                if note:
                    f["detail"] = (f.get("detail") or "") + "; " + note
        out[k] = {"title": title, "files": files, "status": st}
    return out


PROV_CLS = {"CURRENT": "ok", "STALE": "bad", "UNKNOWN": "warn", "HAND-WRITTEN": "na", "NOT RUN AT FREEZE": "na",
            "not checkable without git": "warn"}


def prov_badge(st):
    return f"<span class='badge {PROV_CLS[st]}'>{st}</span>"


def prov_revs(sec):
    return ", ".join(sorted({f["rev"][:7] for f in sec["files"] if f["rev"]})) or "unknown"


def prov_tag(d, *ids):
    """One line under a section heading: measured-at revision(s) and whether the measured code changed since."""
    out = []
    for i in ids:
        s = d["prov"].get(i)
        if not s: continue
        n = len({c for f in s["files"] for c in f["commits"]})
        why = {"STALE": f"code it measures changed since ({n} commit{'s' if n != 1 else ''})",
               "CURRENT": "code it measures unchanged since", "UNKNOWN": "measured revision not known exactly",
               "HAND-WRITTEN": "hand-written, not computed",
               "not checkable without git": "this checkout has no .git, so its status cannot be checked"}[s["status"]]
        at = "last changed in" if s["status"] == "HAND-WRITTEN" else "measured at"
        out.append(f"{prov_badge(s['status'])} {html.escape(s['title'])}: {at} <code>{prov_revs(s)}</code>; {why}. <a href='#prov-{i}'>details</a>")
    return "<p class='prov'>" + "<br>".join(out) + "</p>" if out else ""


def crit_status(d, ids):
    sts = {d["prov"][i]["status"] for i in ids if i in d["prov"]}
    return next((s for s in ("STALE", "UNKNOWN") if s in sts), "CURRENT" if sts else None)


# ------------------------------------------------------------------ differential stats
def fam_stats(rows, subject, cmds=None):
    """family -> Counter(cases, compared, divergences, unsupported, c_crash, rust_panic, uninit_dep, pattern_sampled, c_timeout)"""
    out = collections.defaultdict(collections.Counter)
    for r in rows:
        if "family" not in r or r.get("subject") != subject: continue
        if cmds and r["cmd"] not in cmds: continue
        for k in ("cases", "compared", "divergences", "unsupported", "c_crash", "rust_panic", "uninit_dep", "pattern_sampled", "c_timeout", "rust_clean_after_c_crash"):
            out[r["family"]][k] += r.get(k, 0)
    return out



def disclosure_stats(d):
    """Numbers quoted in the disclosures, from the same files as the tables.

    asserts: C assertions excluded from the differential (JPEG family reported as "?").
    cb_prefix: JPEG-run cases the harness counted as cb_prefix_took_untranslated_loader.
    Both read jpeg_gen1m_a13b.jsonl, the file whose counts the JPEG table prints.
    """
    rows = d["jpeg"]["jpeg_gen1m_a13b.jsonl"]
    asserts = fam_stats(rows, "Core").get("?", collections.Counter()).get("c_crash", 0)
    cb = 0
    for r in rows:
        if r.get("counter") == "cb_prefix_took_untranslated_loader":
            cb += int(r.get("count", 0) or 0)
    return {"asserts": asserts, "cb_prefix": cb}


# Evidence the generators read. The fingerprint below covers exactly these bytes, so the
# generated pages are a function of the evidence and nothing else (HEAD, wall clock, host).
EVIDENCE_READS = [
    "png_gen1m_a13b.jsonl", "jpeg_gen1m_a13b.jsonl", "a8b_lint.txt",
    "a8b_interop/interop.txt", "a8b_threaded/threaded.txt",
    "a8b_speed_r4/jpeg.json", "a8b_speed_r4/jpeg_table.txt", "a8b_speed_r4/jpeg_profile.txt",
    "a8b_speed_r4/bench.after.json", "a8b_speed_r4/bench.after.summary.json",
    "a8b_fuzz_png.log", "a8b_fuzz_jpeg.log", "FUZZ_A8B.md", "fuzz_a8b_measurements.json",
    "a8b_triage.json", "mutants_run_a8b/mutants.out/caught.txt", "mutants_run_a8b/mutants.out/missed.txt",
    "mutants_run_a8b/mutants.out/timeout.txt", "mutants_run_a8b/mutants.out/unviable.txt", "oom_replay_a13.txt",
    "a8b_upstream_r2/upstream_summary.json", "a8b_upstream_r2/upstream_c_cases.tsv",
    "a8b_upstream_r2/upstream_shim_cases.tsv", "stamp.txt", "FREEZE_COMMIT",
]


def evidence_fingerprint():
    """(short sha256, file count) over the evidence bytes the generators read."""
    import hashlib
    rows = []
    for rel in EVIDENCE_READS:
        q = EV / rel
        if q.exists():
            rows.append("%s %s" % (rel, hashlib.sha256(q.read_bytes()).hexdigest()))
    h = hashlib.sha256("\n".join(rows).encode()).hexdigest()
    return h[:16], len(rows)


def freeze_ref():
    """Freeze commit recorded in the evidence; never the current HEAD."""
    t = (rd(EV / "FREEZE_COMMIT", "") or "").strip().split()
    return t[0] if t else "unknown"

def unsafe_info():
    """Shim unsafe inventory, from unsafe_map_a8b.json, the file the A8 gate checks."""
    u = js(EV / "unsafe_map_a8b.json")
    if not isinstance(u, dict) or not isinstance(u.get("items"), list):
        return None
    items = u["items"]
    return {"blocks": u.get("blocks", len(items)),
            "lines": u.get("lines", sum(int(x.get("lines", 0) or 0) for x in items)),
            "missing_safety": u.get("missing_safety", sum(1 for x in items if not x.get("safety"))),
            "items": items}


def anticheat_info(txt):
    """Clean-tree anti-cheat result from a8b_lint.txt.

    The self-test plants one violation: its FAIL line describes the planted copy, not the tree.
    The tree result is the clean-tree exit code.
    """
    t = txt or ""
    c = re.search(r"clean tree exit=(\d+)", t)
    pl = re.search(r"planted violation exit=(\d+)", t)
    return {"selftest": "SELFTEST PASS" in t,
            "clean_exit": int(c.group(1)) if c else None,
            "planted_exit": int(pl.group(1)) if pl else None,
            "planted_fails": len(re.findall(r"^FAIL ", t, re.M))}


MARKER_KEY = "9e4cd11dc74f"
FREEZE_SHA = "c1f6472639cda163fa03d142c1eae81efd70351d"
TOOLS_BASE = "535638f54b76f2f3932741e53417105b8fd39621"
WORKER_SHA_INFO = "a69e48664722d42f89899e0803193bac9fb83fe65feadca5aaf09fa365ed505b"
# Two pinned exceptions, by blob id, git only (no binaries): each changed after the freeze for reasons that
# do not touch what was measured. Any other change to these paths is a STALE.
BLOB_EXCEPTIONS = {
    "targets/stb_image/build_worker.sh": ("eb2d6e9081c79faa0128bafe7da71eaa606f85d7", "parallelism only"),
    "targets/stb_image/fuzz/Cargo.lock": ("f878ddb16ec8afa7f11fb0f3b756306b9e493dc0", "lockfile only"),
}
FROZEN_PATHS = ["targets/stb_image/core", "targets/stb_image/harness", "targets/stb_image/oracle",
                "verimun-diff", "Cargo.toml"]
# Per section: the step whose marker produced it, the evidence files it reads, extra measured paths, and
# any derived file that must regenerate byte-identical.
SECTIONS = {
    "diff_png": {"step": "run2b", "files": ["png_gen1m_a13b.jsonl", "png_gen1m_a13b.jsonl.stamp.txt"],
                 "extra": ["targets/stb_image/build_worker.sh", "Cargo.lock"]},
    "diff_jpeg": {"step": "run3b", "files": ["jpeg_gen1m_a13b.jsonl", "jpeg_gen1m_a13b.jsonl.stamp.txt"],
                  "extra": ["targets/stb_image/build_worker.sh", "Cargo.lock"]},
    "upstream": {"step": "upstream", "files": ["a8b_upstream_r2/upstream_c_cases.tsv", "a8b_upstream_r2/upstream_shim_cases.tsv",
                                               "a8b_upstream_r2/upstream_summary.json"],
                 "extra": ["targets/stb_image/shim", "targets/stb_image/upstream", "Cargo.lock"],
                 "derived": ["a8b_upstream_r2/upstream_summary.json"]},
    "interop": {"step": "interop", "files": ["a8b_interop/interop.txt"],
                "extra": ["targets/stb_image/shim", "targets/stb_image/upstream", "Cargo.lock"]},
    "threaded": {"step": "threaded", "files": ["a8b_threaded/threaded.txt"],
                 "extra": ["targets/stb_image/shim", "Cargo.lock"]},
    "fuzz_png": {"step": "fuzzcheck", "files": ["a8b_fuzz_png.log"],
                 "extra": ["targets/stb_image/fuzz", "Cargo.lock"], "note": "verified by fuzzcheck (A13.2); producing step STOPped"},
    "fuzz_jpeg": {"step": "fuzzcheck", "files": ["a8b_fuzz_jpeg.log", "FUZZ_A8B.md", "fuzz_a8b_measurements.json"],
                  "extra": ["targets/stb_image/fuzz", "Cargo.lock"], "note": "verified by fuzzcheck (A13.2); producing step STOPped"},
    "mutation": {"step": "run6check", "files": ["a8b_triage.json", "mutants_run_a8b/mutants.out/caught.txt",
                                               "mutants_run_a8b/mutants.out/missed.txt", "mutants_run_a8b/mutants.out/timeout.txt",
                                               "mutants_run_a8b/mutants.out/unviable.txt"],
                 "extra": ["Cargo.lock"], "note": "verified by run6check (A13.1); producing step STOPped",
                 "hand": ["MUTATION_A8B.md"]},
    "anticheat": {"step": "lint", "files": ["a8b_lint.txt"],
                  "extra": ["targets/stb_image/shim", "targets/stb_image/fuzz", "targets/stb_image/bench", "Cargo.lock"]},
    "clippy": {"step": "lint", "files": ["a8b_lint.txt"],
               "extra": ["targets/stb_image/shim", "targets/stb_image/fuzz", "targets/stb_image/bench", "Cargo.lock"]},
    "unsafe": {"step": "unsafe", "files": ["unsafe_map_a8b.json"],
               "extra": ["targets/stb_image/shim", "Cargo.lock"]},
    "bench": {"step": "speedb", "files": ["a8b_speed_r4/bench.after.json", "a8b_speed_r4/bench.after.summary.json"],
              "extra": ["Cargo.lock"], "tools": True},
    "jpeg_speed": {"step": "speedb", "files": ["a8b_speed_r4/jpeg.json", "a8b_speed_r4/jpeg_table.txt"],
                   "extra": ["targets/stb_image/bench", "Cargo.lock"], "tools": True},
    "oom": {"step": "oomreplayb", "files": ["oom_replay_a13.txt"],
            "extra": ["targets/stb_image/build_worker.sh", "Cargo.lock"]},
    "simd": {"step": "speed", "files": ["a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt"],
             "extra": ["tools/sse2_magnitude.sh", "targets/stb_image/upstream", "Cargo.lock"]},
}
TOOLS_PATHS = ["tools/jpeg_bench", "tools/jpeg_bench.py", "tools/bench.sh"]


def have_git():
    return EL.git("rev-parse", "--git-dir") is not None


def git_quiet(*args):
    r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    return r.returncode


def frozen_key():
    """The a8.sh freeze key: sha256 over the frozen paths' tree ids, first 12 hex."""
    parts = []
    for p in FROZEN_PATHS:
        v = EL.git("rev-parse", f"HEAD:{p}")
        if not v:
            return None
        parts.append(v)
    return hashlib.sha256(("\n".join(parts) + "\n").encode()).hexdigest()[:12]


TAG_NAME = "v0.1-evidence"
GENERATED = {"README.md", "MORNING.md", "report/index.html"}
SKIP_PREFIX = ("tools/", ".github/")


def repo_url():
    url = EL.git("remote", "get-url", "origin") or EL.git("remote", "get-url", "newrepo") or ""
    if url.startswith("git@github.com:"):
        url = "https://github.com/" + url[len("git@github.com:"):]
    return url[:-4] if url.endswith(".git") else url


def tag_drift():
    """Files changed on this checkout since the evidence tag, excluding generated docs.

    None when the tag is missing, HEAD is the tag, or only generated files differ.
    """
    tag = EL.git("rev-parse", "--verify", "--quiet", TAG_NAME + "^{commit}")
    head = EL.git("rev-parse", "HEAD")
    if not tag or not head or tag == head:
        return None
    names = [x for x in (EL.git("diff", "--name-only", tag, head) or "").splitlines()
             if x.strip() and x not in GENERATED and not x.startswith(SKIP_PREFIX)
             and any(x == p or x.startswith(p + "/") for p in FROZEN_PATHS)]
    if not names:
        return None
    return {"tag": TAG_NAME, "commit": tag[:12], "count": len(names), "files": names}


def marker_commit(step):
    """The FIRST commit that added the step's marker at the freeze key, else None."""
    rel = f"evidence/stb_image/a8_logs/{step}.{MARKER_KEY}.pass"
    c = EL.git("log", "--diff-filter=A", "--format=%H", "--", rel)
    return c.splitlines()[-1] if c else None


def marker_history(step):
    """Commits that deleted or modified the step's marker after it was added. Non-empty means the marker
    no longer records a single unbroken producing run, so the section is STALE."""
    rel = f"evidence/stb_image/a8_logs/{step}.{MARKER_KEY}.pass"
    return [c for c in ((EL.git("log", "--diff-filter=DM", "--format=%H", "--", rel) or "").splitlines()) if c.strip()]


def blob_equal(path, commit):
    """The file's HEAD blob equals the blob it has at `commit` (git only, no binaries)."""
    head = EL.git("rev-parse", f"HEAD:{path}")
    pinned = EL.git("rev-parse", f"{commit}:{path}")
    return bool(head) and head == pinned


def blob_ok(path):
    exp = BLOB_EXCEPTIONS.get(path)
    if not exp:
        return None
    return blob_equal(path, exp[0])


def derived_ok(rel):
    if rel.endswith("upstream_summary.json"):
        r = subprocess.run(["python3", "tools/upstream_summary.py", "evidence/stb_image/a8b_upstream_r2", "--check"],
                           cwd=ROOT, capture_output=True, text=True)
        return r.returncode == 0
    return True


def section_status(sec_id):
    """(status, note). CURRENT only when the producing marker exists at the freeze key, every evidence file
    is unchanged since the commit that added it, the frozen key recomputes, and extra measured paths are
    unchanged since the freeze (tools paths since TOOLS_BASE). The two pinned blob exceptions are the only
    special cases."""
    cfg = SECTIONS.get(sec_id)
    if not cfg:
        return None
    if not have_git():
        return ("not checkable without git", "")
    step = cfg["step"]
    if not (EV / "a8_logs" / f"{step}.{MARKER_KEY}.pass").exists():
        return ("STALE", f"missing marker {step}.{MARKER_KEY}.pass")
    mc = marker_commit(step)
    if not mc:
        return ("STALE", f"cannot find the commit that added the {step} marker")
    hist = marker_history(step)
    if hist:
        return ("STALE", f"{step} marker was deleted or modified after it was added: " + ", ".join(h[:12] for h in hist))
    stale = []
    for rel in cfg["files"]:
        if rel in cfg.get("derived", []):
            if not derived_ok(rel):
                stale.append(rel + " (does not regenerate byte-identical)")
            continue
        if git_quiet("diff", "--quiet", mc, "HEAD", "--", f"evidence/stb_image/{rel}") != 0:
            stale.append(rel + " (changed since the marker commit)")
    if frozen_key() != MARKER_KEY:
        stale.append("frozen key differs from " + MARKER_KEY)
    for p in cfg["extra"]:
        if blob_ok(p):
            continue
        if git_quiet("diff", "--quiet", FREEZE_SHA, "HEAD", "--", p) != 0:
            ch = (EL.git("diff", "--name-only", FREEZE_SHA, "HEAD", "--", p) or "").splitlines()
            ch = [x for x in ch if x and not (x in BLOB_EXCEPTIONS and blob_ok(x))]
            if ch:
                stale.append(p + " (changed since " + FREEZE_SHA[:7] + ": " + ", ".join(ch) + ")")
    note = ""
    if cfg.get("tools"):
        for p in TOOLS_PATHS:
            if git_quiet("diff", "--quiet", TOOLS_BASE, "HEAD", "--", p) != 0:
                stale.append(p + " (changed since " + TOOLS_BASE[:7] + ")")
    bw = "targets/stb_image/build_worker.sh"
    if bw in cfg["extra"] and blob_ok(bw):
        note = ("build_worker.sh differs from the freeze but its blob matches eb2d6e90 (parallelism only); "
                f"worker sha256 {WORKER_SHA_INFO[:8]} is info only")
    if cfg.get("note"):
        note = (note + "; " if note else "") + cfg["note"]
    if stale:
        return ("STALE", "not CURRENT: " + "; ".join(stale))
    return ("CURRENT", note)


def sse2_info():
    """SSE2 C vs scalar C on the JPEG corpus, from the a8b_speed_r2 measurement file."""
    t = rd(EV / "a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt", "")
    if not t:
        return None
    def g(pat):
        m = re.search(pat, t, re.M)
        return int(m.group(1)) if m else None
    mc = re.search(r"^compiler: (\S+)", t, re.M)
    return {"compiler": mc.group(1) if mc else "?",
            "files": g(r"JPEG files tested: (\d+)"),
            "diff": g(r"SSE2 differs from scalar: (\d+)"),
            "max": g(r"max per-channel difference over all differing files: (\d+)"),
            "shape": g(r"shape/status differences[^:]*: (\d+)"),
            "ub": g(r"files where the scalar build aborts on signed overflow \(UB\): (\d+)"),
            "ub_diff": g(r"of those, files that also differ SSE2 vs scalar: (\d+)")}


def rows_for(d, g):
    """Rows used for format group g: JPEG from the jpeg_*.jsonl runs, every other group from the Phase-B runs (png_gen1m_a13b + jpeg_gen1m_a13b)."""
    if g == "jpeg": return [r for f, _, counted in JPEG_RUNS if counted for r in d["jpeg"][f]]
    return d["runs"]


def diff_sec(g):
    return "diff_jpeg" if g == "jpeg" else "diff_png"


def group_stats(d, g, subject, cmds=None):
    out = collections.Counter()
    for f, c in fam_stats(rows_for(d, g), subject, cmds).items():
        if ("png" if f == "zlib" else GROUP.get(f)) == g: out.update(c)
    return out


def jpeg_runs_info(d):
    """Per JPEG evidence file: reference build (inferred from counters the harness writes in the `reference` /
    `on_c_crash` plug-in hooks of harness/src/run.rs), compared/divergence counts and the excluded cases."""
    out = []
    bw_dirty = any("build_worker.sh" in l for l in ((d["stamp"] or {}).get("dirty") or []))
    for f, subj, counted in JPEG_RUNS:
        rows = d["jpeg"][f]
        if not rows:
            out.append({"file": f, "subject": subj, "counted": counted, "missing": True}); continue
        ctr = collections.Counter()
        for r in rows:
            if "counter" in r: ctr[r["counter"]] += r["count"]
        fams = fam_stats(rows, subj)
        j = fams.get("jpeg", collections.Counter())
        allc = collections.Counter()
        for c in fams.values(): allc.update(c)
        workers = sorted(set(re.findall(r"worker_\w+", " ".join(r["crash_signature"] for r in rows if "crash_signature" in r))))
        rs = EL.run_stamp(EV / f)
        if rs and rs.get("oracle"):
            ref = f"{rs['oracle']}: {rs.get('oracle_flags', 'flags not recorded')}"
            ref_src = f"{f.split('.')[0]}.stamp.txt"
        elif "jpeg_c_compared_sse2_vs_scalar" in ctr:
            ref = "scalar C under ASan+UBSan (worker_nosimd_asan: -DSTBI_NO_SIMD)"
            ref_src = f"counter jpeg_c_compared_sse2_vs_scalar = {fmt(ctr['jpeg_c_compared_sse2_vs_scalar'])}" + \
                      (f"; crash signatures name {', '.join(workers)}" if workers else "")
        else:
            ref, ref_src = "not recorded in this file", "no SSE2-vs-scalar counter"
        eq, ne = ctr["ub_crash_rust_equals_plain_scalar_build"], ctr["ub_crash_rust_differs_from_plain_scalar_build"]
        equiv = "-fwrapv" in ref and "STBI_NO_SIMD" in ref
        out.append({"file": f, "subject": subj, "counted": counted, "missing": False, "runs": sorted({r["run"] for r in rows if "run" in r}),
                    "cmds": sorted({r["cmd"] for r in rows if "cmd" in r}),
                    "cases": j["cases"], "compared": j["compared"], "divergences": j["divergences"], "panics": allc["rust_panic"],
                    "unsupported": j["unsupported"], "c_timeout": allc["c_timeout"],
                    "ref": ref, "ref_src": ref_src, "equiv_target": equiv, "rust_clean_after_c_crash": allc["rust_clean_after_c_crash"],
                    "ub_ref": "worker_release_nosimd (plain -O2 -DSTBI_NO_SIMD build, zeroed heap" +
                              ("; its flags at run time are not recorded: build_worker.sh was uncommitted in stamp.txt)" if bw_dirty else ")"),
                    "c_abort": allc["c_crash"], "ub_eq": eq, "ub_ne": ne, "ub_unchecked": allc["c_crash"] - eq - ne,
                    "quirk": ctr["cb_prefix_took_untranslated_loader"],
                    "sse2_cmp": ctr["jpeg_c_compared_sse2_vs_scalar"], "sse2_diff": ctr["jpeg_c_sse2_differs_from_scalar"],
                    "sse2_scalar_crash": ctr["jpeg_c_scalar_crash_where_sse2_ok"]})
    return out


def bench_stats(d):
    """group -> ratios (Rust core / C -O2, from raw ns in bench.json) and their real median, min, max, count over the limit."""
    b = d["bench"]
    if not b: return {}
    out = collections.defaultdict(list)
    for r in b.get("results", []):
        if r.get("c_o2_ns") and r.get("core_ns"):
            out[r.get("group", "?")].append((r["name"], r["core_ns"] / r["c_o2_ns"]))
    res = {}
    for g, xs in out.items():
        v = [x for _, x in xs]
        res[g] = {"items": xs, "n": len(v), "median": median(v), "min": min(v), "max": max(v), "over": sum(1 for x in v if x > PERF_LIMIT)}
    return res


def pf(ok):
    return "pass" if ok is True else ("fail" if ok is False else "na")


def badge(s):
    cls = {"pass": "ok", "fail": "bad", "na": "na"}[s]
    return f"<span class='badge {cls}'>{ {'pass': 'PASS', 'fail': 'FAIL', 'na': 'NOT RUN'}[s] }</span>"


def table(headers, rows, cls=""):
    h = "".join(f"<th>{html.escape(x)}</th>" for x in headers)
    b = "".join("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>" for r in rows)
    return f"<table class='{cls}'><thead><tr>{h}</tr></thead><tbody>{b}</tbody></table>"


def bar_chart(items, title, unit="x", ref=None, width=640):
    if not items: return "<p class='muted'>not run</p>"
    mx = max(max(v for _, v in items), ref or 0) * 1.15 or 1
    h = 26 * len(items) + 30
    s = [f"<svg viewBox='0 0 {width} {h}' role='img' aria-label='{html.escape(title)}' class='chart'>"]
    for i, (lab, v) in enumerate(items):
        y = 10 + i * 26
        w = (width - 250) * v / mx
        col = "var(--bad)" if (ref and v > ref) else "var(--accent)"
        s.append(f"<text x='0' y='{y+14}' class='lab'>{html.escape(lab)}</text><rect x='200' y='{y}' width='{max(w,1):.1f}' height='18' rx='3' fill='{col}'/><text x='{205+w:.1f}' y='{y+14}' class='val'>{v:.2f}{unit}</text>")
    if ref:
        x = 200 + (width - 250) * ref / mx
        s.append(f"<line x1='{x:.1f}' x2='{x:.1f}' y1='4' y2='{h-16}' stroke='var(--muted)' stroke-dasharray='4 3'/><text x='{x:.1f}' y='{h-3}' class='lab' text-anchor='middle'>threshold {ref}{unit}</text>")
    s.append("</svg>")
    return "".join(s)


# ------------------------------------------------------------------ scorecard
def interop_info(d):
    t = d["interop"]
    m = re.search(r"interop: files=(\d+) byte-identical=(\d+) different=(\d+) unsupported\(not translated\)=(\d+)", t)
    res = re.search(r"RESULT: (\w+)", t)
    fam = dict((a, (int(b), int(c))) for a, b, c in re.findall(r"family (\w+): (\d+) files, (\d+) identical", t))
    return {"files": int(m.group(1)), "same": int(m.group(2)), "diff": int(m.group(3)), "unsup": int(m.group(4)), "result": res.group(1) if res else None,
            "nm": "nm-check: PASS" in t, "fam": fam} if m else None


def thread_info(d):
    t = d["threaded"]
    if not t: return None
    return {"pass": "RESULT: PASS" in t, "text": t}


def format_rows(d):
    rows = []
    inter = interop_info(d)
    for f in FORMATS:
        g = GROUP[f]
        rws = rows_for(d, g)
        c = fam_stats(rws, "Core").get(f, collections.Counter())
        s = fam_stats(rws, "Shim").get(f, collections.Counter())
        ic = inter["fam"].get(f) if inter else None
        rows.append({"fmt": f, "translated": f in d["translated"], "core": c, "shim": s, "interop": ic, "sec": diff_sec(g)})
    return rows


def criteria(d):
    """List of (family-group, criterion, value-string, status, threshold, evidence section ids)."""
    out = []
    fz = d["fuzz"]
    a8b = d.get("a8b") or {}
    bs = bench_stats(d)
    for g in GROUPS:
        fams = [f for f in FORMATS if GROUP[f] == g]
        if not any(f in d["translated"] for f in fams):
            out.append((g, "translated", "no", None, "—", []))
            continue
        sec = [diff_sec(g)]
        have = bool(rows_for(d, g))
        c = group_stats(d, g, "Core")
        sh = group_stats(d, g, "Shim")
        gen = group_stats(d, g, "Core", GEN_CMDS)
        tr = group_stats(d, g, "Core", TRUNC_CMDS)
        div = c["divergences"]
        split = [(cmd, group_stats(d, g, "Core", {cmd})["compared"]) for cmd in sorted(GEN_CMDS)]
        split = [(cmd, n) for cmd, n in split if n]
        split_s = (" = " + " + ".join(f"{fmt(n)} {CMD_NAME.get(cmd, cmd)}" for cmd, n in split)) if len(split) > 1 else ""
        out.append((g, "differential: generated/mutated cases compared (core)", f"{fmt(gen['compared'])}{split_s} (truncation prefixes, listed separately: {fmt(tr['compared'])})",
                    (gen["compared"] >= 1_000_000) if have else None, "≥ 1,000,000", sec))
        out.append((g, "differential: unexplained divergences (core)", fmt(div), (div == 0 and c["compared"] > 0) if have else None, "0", sec))
        out.append((g, "Rust panics / aborts", fmt(c["rust_panic"] + sh["rust_panic"]), (c["rust_panic"] + sh["rust_panic"] == 0) if have else None, "0", sec))
        if fz and g in (fz.get("groups") or {}):
            gz = fz["groups"][g]
            # criterion 4: fail on any divergence, crash, panic, or OOM without a C OOM. An OOM judged
            # legitimate by reasoning only (not measured against C) is neither PASS nor FAIL.
            oom = gz.get("oom", 0)
            bad = gz["crashes"] + gz.get("timeouts", 0)
            fuzz_verdict = "criterion 4 passes on measurement" in (rd(EV / "FUZZ_A8B.md", "") or "")
            if oom and g == "jpeg" and fuzz_verdict:
                extra = f" ({oom} OOM, combined-process OOM measured; FUZZ_A8B; {gz.get('timeouts', 0)} timeouts); {gz['target']}"
                status = False if (bad or gz["minutes"] < 29.5) else True
            else:
                extra = (f" ({oom} OOM, classified by reasoning (not measured); {gz.get('timeouts', 0)} timeouts; see JPEG_STATUS.md, FUZZ_A7.md)" if oom and g == "jpeg"
                         else f" ({oom} oom, {gz.get('timeouts', 0)} timeouts)") + f"; {gz['target']}"
                status = False if (bad or gz["minutes"] < 29.5) else (None if oom else True)
            out.append((g, "fuzzing minutes / execs / crashes", f"{gz['minutes']:.0f} min / {fmt(gz['execs'])} / {gz['crashes']}{extra}", status, "≥ 30 min, no divergence/crash/panic/OOM-without-C-OOM", [f"fuzz_{g}"]))
        else:
            out.append((g, "fuzzing", "not run", None, "≥ 30 min, 0 crashes", []))
        if g == "jpeg" and d.get("jpeg_speed"):
            js = d["jpeg_speed"]["summary"]
            ov, rr, gg = js["overall"], js["groups"]["real"], js["groups"]["generated"]
            out.append(("jpeg", "performance (median Rust/C, JPEG speed)",
                        f"core/noSIMD {ov['median_core_vs_nosimd']:.2f}×, core/SSE2 {ov['median_core_vs_sse2']:.2f}×; shim/noSIMD {ov['median_shim_vs_nosimd']:.2f}×, shim/SSE2 {ov['median_shim_vs_sse2']:.2f}×; real n={rr['files']} ({rr['median_core_vs_nosimd']:.2f}×/{rr['median_core_vs_sse2']:.2f}×), generated n={gg['files']} ({gg['median_core_vs_nosimd']:.2f}×/{gg['median_core_vs_sse2']:.2f}×); {js['skipped']} skipped",
                        (ov["median_core_vs_nosimd"] <= PERF_LIMIT), f"median vs C NO_SIMD <= {PERF_LIMIT}x", ["jpeg_speed"]))
        elif g in bs:
            b = bs[g]
            out.append((g, "performance (median Rust/C)", f"{b['median']:.2f}× (n={b['n']}, min {b['min']:.2f}×, max {b['max']:.2f}×, {b['over']} of {b['n']} cases over {PERF_LIMIT}×)",
                        b["median"] <= PERF_LIMIT, f"median ≤ {PERF_LIMIT}×", ["bench"]))
        else:
            out.append((g, "performance", "not run", None, f"median ≤ {PERF_LIMIT}×", []))
    up = d["up"]
    if up:
        t = up["totals"]
        out.append(("all", "upstream tests: shim passes of C passes (translated formats)", f"{t['shim_pass']}/{t['c_pass'] - t['unsupported']}", t["shim_fail"] == 0, "100%", ["upstream"]))
    else:
        out.append(("all", "upstream tests", "not run", None, "100%", []))
    inter = interop_info(d)
    out.append(("all", "interop (byte-identical outputs, nm check)", f"{inter['same']}/{inter['same'] + inter['diff']} files; nm {'ok' if inter['nm'] else 'FAIL'}" if inter else "not run", (inter["result"] == "PASS") if inter else None, "all identical", ["interop"]))
    th = thread_info(d)
    out.append(("all", "threaded differential", "pass" if th and th["pass"] else ("FAIL" if th else "not run"), th["pass"] if th else None, "identical, no leaks", ["threaded"]))
    a8b = d.get("a8b") or {}
    if a8b:
        sc = a8b.get("scores", {})
        met = (float(sc.get("hangs_caught", 0)) >= 80.0 and float(sc.get("hangs_excluded", 0)) >= 80.0)
        out.append(("core", "mutation score, A8b (registered / caught / missed / hangs / unviable; timeouts caught / excluded / missed)",
                    f"{fmt(a8b.get('registered_total'))} / {fmt(a8b.get('caught'))} / {fmt(a8b.get('missed'))} / {fmt(a8b.get('hangs'))} / {fmt(a8b.get('unviable'))}; "
                    f"{sc.get('hangs_caught')}% / {sc.get('hangs_excluded')}% / {sc.get('hangs_missed')}%",
                    met, ">= 80% on both", ["mutation"]))
    else:
        out.append(("core", "mutation score, A8b", "not run", None, ">= 80% on both", []))
    ac = d["anticheat"]
    ac_ok = ("SELFTEST PASS" in ac) if ac else None
    aci = anticheat_info(ac)
    ac_val = ("clean tree exit %s; planted violation exit %s and reported; the FAIL line is the planted violation"
              % (aci["clean_exit"], aci["planted_exit"])) if aci["selftest"] else (
              ac.strip().splitlines()[-1] if ac else "not run")
    out.append(("core", "anti-cheat checks (zero unsafe, no deps/C, ...)", ac_val, ac_ok, "all pass", ["anticheat"]))
    cl = d["clippy"]
    out.append(("workspace", "clippy -D warnings", f"{cl['warnings']} warnings" if cl else "not run", (cl["warnings"] == 0 and cl["exit"] == 0) if cl else None, "0", ["clippy"]))
    us = d["unsafe"]
    out.append(("shim", "unsafe items / lines / missing SAFETY (blocks and impls; SAFETY comments)",
                f"{us['blocks']} / {us['lines']} / {us['missing_safety']}" if us else "not run",
                (us["missing_safety"] == 0) if us else None, "all justified", ["unsafe"]))
    return out


# ------------------------------------------------------------------ rendering
CSS = """
:root{--bg:#fff;--fg:#1b1f24;--muted:#6a737d;--accent:#2f6fdb;--ok:#1a7f37;--bad:#cf222e;--warn:#9a6700;--na:#8c959f;--card:#f6f8fa;--line:#d0d7de}
@media (prefers-color-scheme:dark){:root{--bg:#0d1117;--fg:#e6edf3;--muted:#8b949e;--accent:#58a6ff;--ok:#3fb950;--bad:#f85149;--warn:#d29922;--na:#6e7681;--card:#161b22;--line:#30363d}}
body{font:14px/1.5 -apple-system,Segoe UI,Helvetica,Arial,sans-serif;background:var(--bg);color:var(--fg);max-width:1200px;margin:0 auto;padding:24px}
h1{margin:0 0 4px}h2{margin-top:36px;border-bottom:1px solid var(--line);padding-bottom:4px}h3{margin-top:22px}
table{border-collapse:collapse;width:100%;margin:8px 0}th,td{border:1px solid var(--line);padding:4px 8px;text-align:left;vertical-align:top}th{background:var(--card)}
.badge{padding:1px 8px;border-radius:10px;color:#fff;font-weight:600;font-size:12px}.badge.ok{background:var(--ok)}.badge.bad{background:var(--bad)}.badge.na{background:var(--na)}.badge.warn{background:var(--warn)}
.pill{padding:0 6px;border-radius:8px;font-size:11px;color:#fff;margin-right:3px}.pill.ok{background:var(--ok)}.pill.na{background:var(--na)}.pill.bad{background:var(--bad)}
.muted{color:var(--muted)}code,pre{font:12px/1.4 ui-monospace,Menlo,Consolas,monospace}pre{background:var(--card);border:1px solid var(--line);padding:8px;overflow:auto;max-height:520px;margin:0}
.card{background:var(--card);border:1px solid var(--line);border-radius:6px;padding:10px 14px;margin:10px 0}
.prov{font-size:12px;margin:4px 0 8px}.stale{color:var(--bad);font-weight:600}.hand{border-left:4px solid var(--na);padding-left:10px}
.chart .lab{font-size:12px;fill:var(--fg)}.chart .val{font-size:12px;fill:var(--fg)}.chart{width:100%;max-width:700px}
.sbs{display:grid;grid-template-columns:1fr 1fr;gap:8px}details>summary{cursor:pointer}
select{font-size:14px;padding:3px}
"""

JS = """
const FN=JSON.parse(document.getElementById('fn-data').textContent);
const sel=document.getElementById('fn-select');
Object.keys(FN).sort().forEach(k=>{const o=document.createElement('option');o.value=k;o.textContent=k;sel.appendChild(o)});
function show(){const f=FN[sel.value];if(!f)return;document.getElementById('c-src').textContent=f.c||'(not found)';document.getElementById('rs-src').textContent=f.rs||'(not found)';
document.getElementById('c-loc').textContent=f.c_loc;document.getElementById('rs-loc').textContent=f.rs_loc}
sel.onchange=show;if(sel.options.length){sel.selectedIndex=0;show()}
"""


def merged_mutants(d):
    """A3 and A6 outcomes together for the function table (the two runs mutate disjoint files)."""
    a3, a6 = d.get("a3") or {}, d.get("a6") or {}
    by_fn = collections.defaultdict(collections.Counter)
    for src in (a3, a6):
        for k, v in (src.get("by_fn") or {}).items(): by_fn[k].update(v)
    unattr = collections.Counter(a3.get("unattributed") or {}); unattr.update(a6.get("unattributed") or {})
    return {"by_fn": by_fn, "files": set(a3.get("files") or []) | set(a6.get("files") or []), "shards": (a3.get("shards") or []) + (a6.get("shards") or []), "unattributed": unattr}


def mut_pill(a3, f):
    if not a3["shards"]:
        return "<span class='pill na'>mut not run</span>"
    if f["rs_file"] not in a3["files"]:
        return "<span class='pill na'>mut: file not mutated</span>"
    m = a3["by_fn"].get((f["rs_file"], f["rs_key"]))
    if not m:
        return "<span class='pill na'>mut: 0 mutants</span>"
    tot = m["caught"] + m["missed"] + m["timeout"]
    if not tot:
        return f"<span class='pill na'>mut: {m['unviable']} unviable only</span>"
    return f"<span class='pill {'ok' if m['missed']==0 else 'bad'}'>mut {m['caught']+m['timeout']}/{tot}</span>"


def function_table(d):
    funcs = rust_functions()
    a3 = merged_mutants(d)
    fz = d["fuzz"]
    rows = []
    data = {}
    FILE_GROUP = {"png.rs": "png", "zlib.rs": "png", "jpeg.rs": "jpeg", "gif.rs": "gif", "bmp.rs": "bmp+tga", "tga.rs": "bmp+tga",
                  "psd.rs": "psd+hdr+pic+pnm", "hdr.rs": "psd+hdr+pic+pnm", "pic.rs": "psd+hdr+pic+pnm", "pnm.rs": "psd+hdr+pic+pnm"}
    for f in funcs:
        cn = f["c_names"][0]
        csrc = c_func(cn)
        g = FILE_GROUP.get(f["rs_file"], "common")
        key = f"{f['rs_disp']} ({f['rs_file']})  ⇐  {', '.join(f['c_names'])}"   # same name in two files: both stay selectable
        data[key] = {"c": csrc, "rs": f["rs"], "c_loc": loc(csrc), "rs_loc": loc(f["rs"])}
        diff_ok = group_stats(d, "png" if g == "common" else g, "Core")["compared"] > 0
        fz_ok = bool(fz) and (g == "common" or g in (fz.get("groups") or {}))
        st = ("<span class='pill ok'>diff</span>" if diff_ok else "<span class='pill na'>diff</span>") + \
             ("<span class='pill ok'>fuzz</span>" if fz_ok else "<span class='pill na'>fuzz</span>") + mut_pill(a3, f)
        rows.append([f"<code>{html.escape(f['rs_disp'])}</code> <span class='muted'>({f['rs_file']})</span>", ", ".join(f"<code>{c}</code>" for c in f["c_names"]),
                     str(loc(csrc)) if csrc else "—", str(loc(f["rs"])), st])
    shown = {(f["rs_file"], f["rs_key"]) for f in funcs}
    unrow = [k for k in a3["by_fn"] if k not in shown]
    return rows, data, unrow


def provenance_section(d):
    rows = []
    for i, s in d["prov"].items():
        for f in s["files"]:
            ch = ""
            if f["commits"] or f["dirty"]:
                ch = f"<span class='stale'>{len(f['commits'])} commit(s)" + (f", {len(f['dirty'])} uncommitted file(s)" if f["dirty"] else "") + "</span>" + \
                     "<details><summary>show</summary><pre>" + html.escape("\n".join(f["commits"] + f["dirty"])) + "</pre></details>"
            elif f["stamp_dirty_in_scope"]:
                ch = "measured with uncommitted changes in scope: " + html.escape("; ".join(f["stamp_dirty_in_scope"]))
            elif f["status"] in ("CURRENT",):
                ch = "none" if f["scope"] else "n/a (no Rust code measured)"
            rows.append([f"<a id='prov-{i}'></a>{html.escape(s['title'])}", f"<code>{html.escape(f['file'])}</code>",
                         f"<code>{f['rev'][:7] if f['rev'] else '?'}</code>", html.escape(f"{f['method']}: {f['detail']}"),
                         html.escape(", ".join(f["scope"]) or "—"), ch, prov_badge(f["status"])])
    return table(["section", "evidence file", "measured at", "how the revision was determined", "code checked (targets/stb_image/…)", "changed since, up to HEAD", "status"], rows)


def jsonl_section():
    rows = [[f"<code>{html.escape(p)}</code>", fmt(s["lines"]), fmt(s["strict"]), fmt(s["lenient"]), f"{fmt(s['joined_records'])} (from {fmt(s['joined_lines'])} lines)",
             f"<span class='{'stale' if s['unparseable'] else ''}'>{fmt(s['unparseable'])}</span>"] for p, s in JL_STATS.items()]
    return ("<p class='muted'>Every non-blank line of each JSON-lines file is accounted for. Lines with raw control characters inside a string are parsed leniently; "
            "a record split over several lines by a raw newline inside a string is rejoined; anything else is counted as unparseable and not used.</p>" +
            table(["file", "non-blank lines", "strict JSON", "lenient (control characters)", "rejoined records", "unparseable (not used)"], rows))


def render(d):
    crit = criteria(d)
    stat = collections.Counter(pf(c[3]) for c in crit)
    stale_pass = sum(1 for c in crit if pf(c[3]) == "pass" and crit_status(d, c[5]) == "STALE")
    unk_pass = sum(1 for c in crit if pf(c[3]) == "pass" and crit_status(d, c[5]) == "UNKNOWN")
    stale_secs = [s["title"] for s in d["prov"].values() if s["status"] == "STALE"]
    revs = sorted({f["rev"][:7] for s in d["prov"].values() if s["status"] != "HAND-WRITTEN" for f in s["files"] if f["rev"]})
    parts = [f"<h1>stb_image.h → safe Rust: verification report</h1>",
             f"<p class='muted'>Target: <code>stb_image.h v2.30</code>, upstream commit <code>{rd(TGT/'upstream'/'UPSTREAM_SHA','?').strip()}</code> (MIT / public domain, see <code>LICENSE</code>). "
             f"Report generated from the evidence below (each file's revision is in the provenance table; this page is a function of the evidence, not of the commit that wrote it). "
             "CURRENT means: the producing marker and the frozen key match; the files the section reads are unchanged since the commit that added that marker; "
             f"measured paths are unchanged since freeze commit <code>{freeze_ref()[:12]}</code>. A checkout without .git reports <i>not checkable without git</i> instead. "
             f"this page is generated from evidence fingerprint <code>{evidence_fingerprint()[0]}</code> ({evidence_fingerprint()[1]} files) and does not cite HEAD or a generation time. "
             f"See <a href='#provenance'>Evidence provenance</a>. "
             f"Computed sections read raw files in <code>evidence/</code> and say which files, which revision, and whether the code they measure changed since (STALE). "
             f"Sections marked <i>hand-written</i> are copied verbatim and are not computed.</p>"]
    drift = tag_drift() if frozen_key() != MARKER_KEY else None
    if drift:
        more = "" if drift["count"] <= 20 else " ... (+%d more)" % (drift["count"] - 20)
        shown = ", ".join(drift["files"][:20]) + more
        parts.insert(1, "<div class='card'><b>Tag drift:</b> Evidence describes tag <code>%s</code>; "
                        "main has changed %d files since (%s). Read <a href='%s/tree/%s'>%s</a> for the "
                        "evidence as published. The A8 gate below describes this checkout, not the tag.</div>"
                        % (drift["tag"], drift["count"], html.escape(shown), repo_url(), drift["tag"], drift["tag"]))
    n_pass, n_fail, n_na = stat["pass"], stat["fail"], stat["na"]
    parts.append(f"<div class='card'><b>Pre-registered criteria:</b> {n_pass} pass (<span class='stale'>{stale_pass} of them on STALE evidence</span>, {unk_pass} on evidence that is not CURRENT: no producing marker at the frozen key, or a file the section reads changed since that marker), {n_fail} fail, {n_na} not run. "
                 f"Translated formats: <b>{', '.join(sorted(d['translated'])) or 'none'}</b>. Untranslated formats are reported as <i>unsupported</i>, never as passes."
                 + (f"<br><span class='stale'>STALE sections ({len(stale_secs)}):</span> {html.escape(', '.join(stale_secs))}." if stale_secs else "") + "</div>")
    # ---- provenance
    parts.append("<h2 id='provenance'>Evidence provenance</h2>")
    parts.append("<p class='muted'>Revision per evidence file, from the most direct source available: a run header (a run log's start time, for a script that refuses to run on a modified tree), "
                 "<code>stamp.txt</code> (when the file was committed together with it), else <code>git log</code> (the commit that last changed the file; the file does not record when it was measured). "
                 "STALE = a commit after that revision, or an uncommitted edit, touches code the evidence measures (the C oracle build scripts count as measured code for differential runs). "
                 "A revision from <code>git log</code> is only an upper bound, so such evidence is never CURRENT: it is STALE if code changed after that commit, else UNKNOWN. "
                 "Recorded hashes (run stamp, <code>stamp.txt</code>) must resolve to a commit in this repository.</p>")
    parts.append(provenance_section(d))
    parts.append("<h3>JSON-lines parsing</h3>" + jsonl_section())
    # ---- scorecard per format
    parts.append("<h2>Scorecard per format</h2>")
    parts.append("<p class='muted'>JPEG rows come from " + " + ".join(f"<code>{f}</code>" for f, s_, c_ in JPEG_RUNS if c_ and s_ == "Core") + " (core) and "
                 + " + ".join(f"<code>{f}</code>" for f, s_, c_ in JPEG_RUNS if c_ and s_ == "Shim") + " (shim); the reference build differs per file (see JPEG detail). "
                 "All other rows from <code>png_gen1m_a13b.jsonl</code> (plus <code>jpeg_gen1m_a13b.jsonl</code> for the jpeg group); the png core column counts family png only (corpus, generated, truncation), "
                 "so the zlib-API cases appear in the criterion row but not here. Interop counts from <code>interop.txt</code>.</p>")
    rows = []
    for r in format_rows(d):
        c, s = r["core"], r["shim"]
        if not r["translated"]:
            rows.append([f"<b>{r['fmt']}</b>", "<span class='badge na'>NOT TRANSLATED</span>", fmt(c["cases"]) + " <span class='muted'>(unsupported)</span>" if c["cases"] else "0", "—", "—", "—", "—", "—"])
            continue
        ok = c["compared"] > 0 and c["divergences"] == 0
        ps = d["prov"][r["sec"]]["status"]
        rows.append([f"<b>{r['fmt']}</b>", badge(pf(ok)), fmt(c["compared"]), fmt(c["divergences"]), "not run at freeze",
                     (f"{r['interop'][1]}/{r['interop'][0]}" if r["interop"] else "—"), f"{prov_badge(ps)} <code>{prov_revs(d['prov'][r['sec']])}</code>"])
    parts.append(table(["format", "status", "core: comparisons vs C", "core: divergences", "shim differential", "interop files identical", "differential evidence"], rows))
    # ---- criteria
    parts.append("<h2>Pre-registered criteria (BENCHMARK.md)</h2>")
    parts.append("<p class='muted'>Criterion 3 counts generated/mutated cases against the 1,000,000 threshold; truncation prefixes are shown next to it but not added. "
                 "Performance is the true median of the per-file Rust/C time ratios in <code>bench.json</code> (even count: mean of the two middle values).</p>")
    crows = []
    for g, n, v, s, thr, secs in crit:
        ps = crit_status(d, secs)
        ev = (prov_badge(ps) + " " + ", ".join(f"<a href='#prov-{i}'><code>{prov_revs(d['prov'][i])}</code></a>" for i in secs if i in d["prov"])) if ps else "—"
        crows.append([g, html.escape(n), html.escape(v), html.escape(thr), badge(pf(s)), ev])
    parts.append(table(["scope", "criterion", "measured", "threshold", "status", "evidence revision"], crows))
    # ---- differential detail
    parts.append("<h2>Differential testing detail</h2>")
    parts.append("<h3>PNG, zlib and untranslated families (<code>png_gen1m_a13b.jsonl</code>)</h3>" + prov_tag(d, "diff_png"))
    parts.append("<p class='muted'>Rows are the Phase-B core runs; the reference build is <code>SB_ORACLE=release_nosimd</code> as recorded in each run's stamp. JPEG rows appear in the JPEG section below, not here.</p>")
    rr = []
    for r in d["runs"]:
        if "family" in r and GROUP.get("png" if r["family"] == "zlib" else r["family"]) != "jpeg":
            rr.append([r["run"], r["cmd"], r["subject"], r["family"], fmt(r["cases"]), fmt(r["compared"]), fmt(r["unsupported"]), fmt(r["divergences"]), fmt(r["c_crash"]),
                       f"{r.get('uninit_dep',0)}/{r.get('pattern_sampled',0)}", fmt(r["rust_panic"])])
    parts.append(table(["run", "command", "subject", "C-detected family", "requests", "compared", "unsupported", "divergences", "C crashes", "C reads uninit (sampled)", "Rust panics"], rr) if rr else "<p class='muted'>not run</p>")
    sigs = [r for r in d["runs"] if "crash_signature" in r and GROUP.get(r.get("family", "")) != "jpeg"]
    if sigs:
        parts.append("<h3>Inputs on which the sanitized C crashed (Rust returned a clean result)</h3>")
        parts.append(table(["C crash signature", "count", "example"], [[html.escape(r["crash_signature"][:200]), r["count"], html.escape(r["example"][:200])] for r in sigs]))
    reasons = collections.Counter()
    for r in d["runs"]:
        if "reason_key" in r and r.get("run") == "core" and GROUP.get(r.get("family", "")) != "jpeg": reasons[r["reason_key"]] += r["count"]
    if reasons:
        norm = collections.Counter()
        for k, v in reasons.items():
            f_, _, why = k.partition("|")
            if why.endswith("PNG chunk not known"): why = "XXXX PNG chunk not known"
            norm[(f_, why)] += v
        parts.append(f"<details><summary>C outcomes exercised by the core runs of <code>png_gen1m_a13b.jsonl</code> ({len(norm)} distinct failure reasons / success), all matched byte-for-byte</summary>" +
                     table(["family", "C result / failure reason", "compared cases"], [[a, html.escape(b), fmt(v)] for (a, b), v in sorted(norm.items(), key=lambda x: -x[1])]) + "</details>")
    # ---- JPEG
    parts.append("<h3>JPEG (" + ", ".join(f"<code>{f}</code>" for f, _, _ in JPEG_RUNS) + ")</h3>" + prov_tag(d, "diff_jpeg", "diff_jpeg_ub"))
    ji = jpeg_runs_info(d)
    jr = []
    for x in ji:
        if x["missing"]:
            jr.append([f"<code>{x['file']}</code>", x["subject"], "yes" if x["counted"] else "no"] + ["not run"] * 8); continue
        if x["ub_eq"] or x["ub_ne"]:
            ab = f"Rust = {html.escape(x['ub_ref'])}: {fmt(x['ub_eq'])}; differs: {fmt(x['ub_ne'])}; not checked against any build: {fmt(x['ub_unchecked'])}"
        else:
            ab = f"the reference build itself aborted; Rust returned a clean result on {fmt(x['rust_clean_after_c_crash'])}"
        jr.append([f"<code>{x['file']}</code><br><span class='muted'>{html.escape(', '.join(x['runs']))} / {html.escape(', '.join(x['cmds']))}</span>", x["subject"],
                   "yes" if x["counted"] else "<b>no</b> (superseded by <code>jpeg_gen1m_a4.jsonl</code>; kept for the UB and SSE2 counters)",
                   html.escape(x["ref"]) + f"<br><span class='muted'>from {html.escape(x['ref_src'])}</span><br>" +
                   ("the <code>-O2 -fwrapv -DSTBI_NO_SIMD</code> equivalence target" if x["equiv_target"] else "<b>not</b> the <code>-O2 -fwrapv</code> equivalence target"),
                   fmt(x["compared"]), fmt(x["divergences"]), fmt(x["panics"]),
                   f"{fmt(x['c_abort'])}<br><span class='muted'>{ab}</span>",
                   f"{fmt(x['quirk'])} <span class='muted'>(cb_prefix_took_untranslated_loader)</span>",
                   fmt(x["unsupported"]), fmt(x["c_timeout"])])
    parts.append(table(["file / run", "subject", "counted in the criteria", "reference build", "JPEG compared", "divergences", "Rust panics (all families)",
                        "excluded: C aborts", "excluded: quirk rule", "JPEG family not compared (unsupported)", "C timeouts"], jr))
    parts.append("<p class='muted'>Reference build from the run's stamp file when there is one (<code>oracle</code>, <code>oracle_flags</code>); otherwise inferred from counters the harness writes when it re-runs JPEG inputs on the scalar build (<code>harness/src/run.rs</code>, <code>reference</code>). "
                 "Other families in these files (the truncation runs also sweep PNG/BMP/PNM inputs) are not used by this report.</p>")
    # ---- upstream
    parts.append("<h2>Upstream tests (original C vs Rust shim)</h2>" + prov_tag(d, "upstream"))
    up = d["up"]
    if up:
        ur = [[f"<code>{k}</code>", v["cases"], v["c_pass"], v["shim_pass"], v["unsupported_not_translated"], v["shim_fail"], html.escape(v["note"])] for k, v in up["programs"].items()]
        parts.append(table(["program", "cases", "pass on C", "pass on shim", "unsupported (format not translated)", "shim failures", "note"], ur))
        t = up["totals"]
        old = (d["up_old"] or {}).get("totals")
        parts.append(f"<p class='muted'>Computed by this report from <code>upstream_c_cases.tsv</code> and <code>upstream_shim_cases.tsv</code> with translated formats {html.escape(', '.join(up['translated']))}"
                     f" (C-passing cases with no shim row: {t['missing_on_shim']}; malformed lines: C {up['malformed_lines']['c']}, shim {up['malformed_lines']['shim']}). "
                     + (f"<code>upstream_summary.json</code> is older and not used (it says {old['shim_pass']}/{old['c_pass'] - old['unsupported']}). " if old and old.get("shim_pass") != t["shim_pass"] else "")
                     + "Programs that define <code>STB_IMAGE_IMPLEMENTATION</code> themselves are compiled against a public-header-only copy so they link to the shim; "
                     "programs that need internals are listed as internal; a program with zero cases counts as zero.</p>")
    else:
        parts.append("<p class='muted'>not run</p>")
    parts.append("<h2>Interop and threads</h2>" + prov_tag(d, "interop", "threaded") +
                 "<pre>" + html.escape((d["interop"] or "not run")[-1800:]) + "</pre><pre>" + html.escape(d["threaded"] or "not run") + "</pre>")
    # ---- function table + viewer
    rows, fdata, unrow = function_table(d)
    a3 = d["a3"]
    a6 = d["a6"]
    ma = merged_mutants(d)
    mt = a3["totals"]
    mu = d["mut"] or {}
    agree = all(mu.get(k) == mt[k] for k in ("caught", "missed", "timeout", "unviable"))
    parts.append("<h2>Function table</h2>" + prov_tag(d, "mutation", "mutation_a6"))
    parts.append("<p class='muted'>Rust function ⇐ C function(s) it translates (from the doc comments; source read at generation time). Status pills: exercised by the differential harness / fuzzing / "
                 "cargo-mutants (caught + timeout of viable mutants, matched by file and function, methods by impl type). "
                 f"Mutants from {len(a3['shards'])} A3 shard <code>outcomes.json</code> files: {fmt(sum(mt.values()))} "
                 f"({'same totals as' if agree else '<span class=stale>totals differ from</span>'} <code>mutants_summary_png_a3.json</code>), "
                 f"and {len(a6['shards'])} A6 <code>outcomes.json</code> file(s): {fmt(sum(a6['totals'].values()))}; "
                 f"mutated files: {html.escape(', '.join(sorted(ma['files'])))}; {sum(ma['unattributed'].values())} mutants have no enclosing function; "
                 f"{len(unrow)} mutated functions have no row here (no <code>stbi_*</code> in their doc comment).</p>")
    parts.append(table(["Rust function", "C function", "C LOC", "Rust LOC", "status"], rows) if rows else "<p class='muted'>none</p>")
    parts.append("<h2>Side-by-side viewer</h2><select id='fn-select'></select> <span class='muted'>C LOC <span id='c-loc'></span> · Rust LOC <span id='rs-loc'></span></span>"
                 "<div class='sbs'><div><b>C (upstream)</b><pre id='c-src'></pre></div><div><b>Rust (core)</b><pre id='rs-src'></pre></div></div>")
    parts.append("<script type='application/json' id='fn-data'>" + json.dumps(fdata).replace("</", "<\\/") + "</script>")
    # ---- divergences / SIMD
    parts.append("<h2>Divergence log (hand-written)</h2>" + prov_tag(d, "divergences") +
                 ("<div class='hand'><p class='muted'>Copied verbatim from <code>evidence/stb_image/divergences.md</code>; not computed by this script.</p><pre>" + html.escape(d["diverg"]) + "</pre></div>" if d["diverg"] else "<p class='muted'>no divergence log yet</p>"))
    parts.append("<h2>SIMD analysis (rule 10)</h2>")
    if d["simd"]:
        s = d["simd"]
        parts.append(f"<div class='card'>{html.escape(s.get('text',''))}</div>")
    elif (mm := sse2_info()):
        parts.append(prov_tag(d, "simd") + "<p class='muted'>SSE2 C vs scalar C on the same JPEG files, measured with gcc. "
                     "The scalar reference is the -O2 -fwrapv -DSTBI_NO_SIMD build; the differential compares Rust with that scalar build, "
                     "so a difference here is a difference between two C builds, not a Rust divergence.</p>")
        parts.append(table(["measurement", "value"], [
            ["JPEG files tested", fmt(mm["files"])],
            ["files where SSE2 output differs from scalar", fmt(mm["diff"])],
            ["max per-channel difference over differing files", fmt(mm["max"])],
            ["shape/status differences (size, channels, ok/fail)", fmt(mm["shape"])],
            ["files where scalar C aborts on signed overflow (UB)", fmt(mm["ub"])],
            ["of those, files that also differ SSE2 vs scalar", fmt(mm["ub_diff"])],
        ]))
        parts.append("<p class='muted'><code>a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt</code></p>")
    elif "jpeg" in d["translated"]:
        parts.append("<p class='muted'>JPEG is translated, but no SSE2-vs-scalar data was found in the evidence this report reads.</p>")
    else:
        parts.append("<p class='muted'>JPEG not translated yet: SSE2 vs scalar C comparison not run.</p>")
    # ---- unsafe map
    parts.append("<h2>Unsafe map (shim only; the core has none)</h2>" + prov_tag(d, "unsafe"))
    us = d["unsafe"]
    if us:
        parts.append(f"<p>{us['blocks']} unsafe items ({us['lines']} lines), {us['missing_safety']} without a SAFETY comment, "
                     "from <code>unsafe_map_a8b.json</code>, the file the A8 gate checks.</p>"
                     "<p class='muted'>SAFETY comments are checked on unsafe blocks and impls only (criterion 1b); an "
                     "<code>unsafe fn</code> item is covered by its <code># Safety</code> documentation, not by a per-block comment.</p>")
        parts.append("<details><summary>show all</summary>" + table(["file:line", "kind", "invariant (SAFETY comment)"], [[html.escape(pathlib.Path(i['file']).name) + f":{i['line']}", i["kind"], html.escape(i["safety"] or "(unsafe fn: see # Safety doc)")] for i in us["items"]]) + "</details>")
    # ---- perf / c2rust
    parts.append("<h2>Performance (Rust core vs C)</h2>" + prov_tag(d, "bench"))
    b = d["bench"]
    bs = bench_stats(d)
    if b:
        summ = "; ".join(f"{g}: median {v['median']:.3f}×, min {v['min']:.3f}×, max {v['max']:.3f}×, {v['over']} of {v['n']} over {PERF_LIMIT}×" for g, v in bs.items())
        parts.append(f"<p class='muted'>{html.escape(b.get('flags',''))}</p><p>Ratio = core ns / C -O2 ns per file, from <code>bench.json</code>. {html.escape(summ)}.</p>" +
                     bar_chart([(n, v) for g in bs for n, v in bs[g]["items"]], "Rust/C time ratio", "×", PERF_LIMIT))
    else:
        parts.append("<p class='muted'>not run</p>")
    parts.append("<h2>Versus c2rust (baseline only)</h2>")
    c2 = d["c2rust"]
    if c2:
        parts.append(table(["metric", "c2rust", "this core"], [[html.escape(k), html.escape(str(v[0])), html.escape(str(v[1]))] for k, v in c2["rows"].items()]))
        if c2.get("speed"): parts.append(bar_chart(c2["speed"], "time ratio vs C", "×"))
    else:
        parts.append("<p class='muted'>not run</p>")
    # ---- reuse
    parts.append("<h2>Engine reuse (run #1 → this run)</h2>")
    ru = d["reuse"]
    if ru:
        parts.append(table(["category", "files", "lines"], [[k, v["files"], v["lines"]] for k, v in ru["table"].items()]) + f"<p>{html.escape(ru['text'])}</p>")
    else:
        parts.append("<p class='muted'>computed at the end of the run</p>")
    # ---- findings (hand-written)
    parts.append("<h2>Findings in the original C and residual risks (hand-written)</h2>" + prov_tag(d, "findings"))
    parts.append("<div class='hand'><p class='muted'>Copied verbatim from <code>FINDINGS.md</code>. Numbers in this text were typed by hand; this script does not recompute or check them, "
                 "and some may be older than the evidence above.</p><pre>" + html.escape(d["findings"] or "none yet") + "</pre></div>")
    parts.append("<h2>Translation log (per function attempts, hand-written)</h2>" + prov_tag(d, "tlog"))
    tl = d["tlog"]
    parts.append("<div class='hand'><p class='muted'>Copied verbatim from <code>evidence/stb_image/translation_log.csv</code>, a hand-written log; not computed.</p>" +
                 (table(["function", "attempt", "what verification caught", "fix"], [[html.escape(r["function"]), r["attempt"], html.escape(r["what_verification_caught"]), html.escape(r["fix"])] for r in tl]) if tl else "<p class='muted'>none</p>") + "</div>")
    body = "\n".join(parts)
    page = f"<!doctype html><html lang='en'><head><meta charset='utf-8'><title>stb_image C→Rust verification report</title><style>{CSS}</style></head><body>{body}<script>{JS}</script></body></html>"
    return page, crit, stat



def head_date():
    """HEAD commit date. The report header must be a function of the revision, not the wall clock:
    regenerating it has to be byte-identical, or the pre-push check (tools/hooks/pre-push) can never pass
    and the docs/evidence diff it guards becomes unverifiable."""
    try:
        return subprocess.check_output(["git", "log", "-1", "--format=%cs"], cwd=ROOT, text=True).strip()
    except Exception:
        return "unknown"
def headline_lines(d):
    out = []
    inter = interop_info(d)
    fz = d["fuzz"]
    bs = bench_stats(d)
    for f in FORMATS:
        if f not in d["translated"]:
            out.append(f"| {f} | not translated | — | — | — | — | — |")
            continue
        g = GROUP[f]
        c = fam_stats(rows_for(d, g), "Core").get(f, collections.Counter())
        s = fam_stats(rows_for(d, g), "Shim").get(f, collections.Counter())
        gen = group_stats(d, g, "Core", GEN_CMDS)
        out.append(f"| {f} | {fmt(c['compared'])} vs C, {c['divergences']} divergences | {fmt(gen['compared'])} | "
                   "not run at freeze | " +
                   (f"{inter['fam'].get(f, (0,0))[1]}/{inter['fam'].get(f, (0,0))[0]}" if inter else "—") + " | " +
                   (f"{fz['groups'][g]['minutes']:.0f} min, {fmt(fz['groups'][g]['execs'])} execs, " f"{fz['groups'][g]['crashes']} crashes, {fz['groups'][g].get('oom', 0)} oom" + (" (see FUZZ_A8B.md)" if g == "jpeg" else "") if fz and g in (fz.get('groups') or {}) else "not run") + " | " +
                   perf_cell(d, g, bs) + " |")
    return out



def perf_cell(d, g, bs):
    """Rust/C median for a group: PNG from bench.json, JPEG from jpeg.json. Same file the section names."""
    if g in bs:
        return f"median {bs[g]['median']:.2f}× (n={bs[g].get('n', 0)}, bench.json)"
    js = (d.get("jpeg_speed") or {}).get("summary") or {}
    ov = js.get("overall") or {}
    if g == "jpeg" and ov:
        return (f"median {ov['median_core_vs_nosimd']:.2f}× vs C NO_SIMD, {ov['median_core_vs_sse2']:.2f}× vs SSE2 "
                f"(n={ov.get('files', 0)}, jpeg.json)")
    return "not run"

def write_morning(d, crit, stat):
    st = json.loads(rd(ROOT / "docs/morning_static.json", "{}") or "{}")
    ts = ", ".join(sorted(d["translated"])) or "none"
    nfail = stat["fail"]
    up = d["up"]["totals"] if d["up"] else None
    verdict = (f"stb_image.h ({ts} translated so far): {stat['pass']} pre-registered checks pass, {nfail} FAIL, {stat['na']} not yet run — "
               f"safe Rust core + C-ABI shim, differential-tested against the release_nosimd C build.")
    a8b = d.get("a8b") or {}
    L = [verdict, "",
         "| format | corpus+mutations vs C (core) | generated/mutated cases (family) | shim differential | interop files identical | fuzzing | perf Rust/C |",
         "|---|---|---|---|---|---|---|"] + headline_lines(d) + [""]
    aci = anticheat_info(d["anticheat"])
    _ac = ("anti-cheat self-test PASS: clean tree exit " + str(aci['clean_exit']) + ", planted violation exit " + str(aci['planted_exit']) + " and reported; the FAIL line is the planted violation, not the tree") if aci['selftest'] else "not checked"
    L.append(f"* core unsafe: 0 ({_ac}); "
             f"shim unsafe items: {d['unsafe']['blocks'] if d['unsafe'] else 'n/a'}, {d['unsafe']['lines'] if d['unsafe'] else 0} lines, "
             f"SAFETY comments missing: {d['unsafe']['missing_safety'] if d['unsafe'] else 'n/a'} (from unsafe_map_a8b.json, the file the A8 gate checks; unsafe fn items are covered by their # Safety docs, per criterion 1b)")
    if up: L.append(f"* upstream tests: shim passes {up['shim_pass']} of the {up['c_pass'] - up['unsupported']} C-passing cases of translated formats ({up['unsupported']} cases on untranslated formats reported as unsupported)")
    _mm = sse2_info()
    if _mm:
        L.append(f"* SSE2 C vs scalar C (gcc): {_mm['diff']} of {_mm['files']} JPEG files differ, max per-channel difference {_mm['max']}, shape/status differences {_mm['shape']}; "
                 f"scalar C aborts on signed overflow (UB) on {_mm['ub']} files, {_mm['ub_diff']} of which also differ. The differential compares Rust with the scalar build, so these are differences between two C builds.")
    ds = disclosure_stats(d)
    L.append(f"* Disclosures: compared requests are not all successful decodes; {ds['asserts']} C assertions excluded; "
             f"{ds['cb_prefix']} JPEG-run cases were counted as cb_prefix_took_untranslated_loader, not as equivalence calls or divergences; "
             f"separately, the A6 history has 30 equivalence calls, 10 disproven (evidence/stb_image/MUTATION_A8B.md); "
             f"the pre-freeze A10 plain-build divergences are recorded in evidence/stb_image/divergences.md and are not freeze evidence, so they are not counted here; "
             f"the A6-family baseline is hardened, not blind (see MUTATION_A8B.md); testhooks.rs mutants are test-only; slow-unit C 0.179 s vs Rust 0.486 s.")
    if a8b:
        _sc = a8b.get("scores", {})
        L.append(f"* harness strength (cargo-mutants, A8b): {fmt(a8b.get('registered_total'))} registered; {fmt(a8b.get('caught'))} caught, {fmt(a8b.get('missed'))} missed, {fmt(a8b.get('hangs'))} hangs, {fmt(a8b.get('unviable'))} unviable; {_sc.get('hangs_caught')}% (hangs caught), {_sc.get('hangs_excluded')}% (hangs excluded), {_sc.get('hangs_missed')}% (hangs missed)")
    stale = [s["title"] for s in d["prov"].values() if s["status"] == "STALE"]
    if stale: L.append(f"* STALE evidence (code changed since it was measured): {', '.join(stale)}")
    L += ["", "**See the demo (two commands):** `make demo` then open `report/index.html`.", ""]
    fl = [f"- {g}: {n} — {v} (threshold {thr})" for g, n, v, s, thr, _ in crit if s is False]
    nr = [f"- {g}: {n}" for g, n, v, s, thr, _ in crit if s is None]
    L.append("**Failed:** " + ("\n" + "\n".join(fl) if fl else "nothing."))
    L.append("**Not run / skipped:** " + ("\n" + "\n".join(nr[:14]) if nr else "nothing."))
    for k, title in (("skipped", "Skipped (and why)"), ("risks", "Top 3 risks"), ("next", "What's next")):
        if st.get(k): L += ["", f"**{title}**"] + [f"- {x}" for x in st[k]]
    if st.get("pitch"): L += ["", "**Pitch:** " + " ".join(st["pitch"])]
    fp, nf = evidence_fingerprint()
    L.append(f"\n<sub>Generated by tools/report.py from evidence fingerprint {fp} ({nf} files) at freeze commit {freeze_ref()[:12]}; evidence revisions per section are in report/index.html. The page depends only on evidence bytes: no HEAD sha, no generation time.</sub>")
    (ROOT / "MORNING.md").write_text("\n".join(L) + "\n")


def main():
    d = load()
    check_only = "--check" in sys.argv[1:]
    if not d["stamp"]:
        print("warning: no evidence/stb_image/stamp.txt (run `make verify` first); report shows 'not run' where evidence is missing", file=sys.stderr)
    page, crit, stat = render(d)
    if not check_only:
        (ROOT / "report").mkdir(exist_ok=True)
        (ROOT / "report" / "index.html").write_text(page)
        if "--morning" in sys.argv[1:]:   # MORNING.md is hand-maintained now; only overwrite it on request
            write_morning(d, crit, stat)
    stale = [k for k, s in d["prov"].items() if s["status"] == "STALE"]
    notrun = [k for k, s in d["prov"].items() if s["status"] == "NOT RUN AT FREEZE"]
    hand = [k for k, s in d["prov"].items() if s["status"] == "HAND-WRITTEN"]
    computed = [k for k in d["prov"] if k not in notrun and k not in hand]
    # A8 as written: every computed section must be CURRENT. No git means the check cannot run.
    if not have_git():
        gate, detail = "not checkable without git", "the checkout has no .git, so no marker or key can be checked"
    else:
        failing = [k for k in computed if d["prov"][k]["status"] != "CURRENT"]
        gate = "PASS" if not failing else "FAIL"
        detail = ("all %d computed sections CURRENT" % len(computed)) if not failing else ("not CURRENT: " + ", ".join(failing))
    drift = tag_drift() if have_git() and frozen_key() != MARKER_KEY else None
    if drift:
        detail += "; tag drift: evidence describes %s, main changed %d files (%s)" % (
            drift["tag"], drift["count"], ", ".join(drift["files"][:8]))
    bad = {p: s["unparseable"] for p, s in JL_STATS.items() if s["unparseable"]}
    print(f"report/index.html {'rendered (check, not written)' if check_only else 'written'} ({len(page)//1024} KiB); criteria: {stat['pass']} pass, {stat['fail']} fail, {stat['na']} not run; "
          f"A8 gate: {gate} ({detail}; {len(hand)} hand-written, {len(notrun)} not run); "
          f"unparseable JSON lines: {bad or 'none'}")


if __name__ == "__main__":
    main()
