#!/usr/bin/env python3
"""Pipeline reuse of a new target versus stb_image (new-target skill, step 4).

Every tool/script file of targets/<new>/ (upstream/ and corpus data excluded) is paired with its stb_image
counterpart (same relative path, or the renames below) and classified:
  unchanged  byte-identical to the stb_image file
  modified   the stb_image file exists but differs; `kept` = lines of the new file inside difflib matching blocks
  new        no counterpart
Shared pipeline files (verimun-diff, tools/) the new target runs are listed as reused unchanged iff `git diff BASE HEAD`
is empty for them (BASE = the target's pre-registration tag) and the working tree has no edits.

Lines = non-blank lines. The plug-in glue comparison uses tools/verimun_diff_reuse.py's metric (non-blank, not a pure
`//` comment) and its module set, so it is comparable with the stb_image baseline it prints.
Usage: python3 -I tools/target_reuse.py <new> [--base REV]
"""
import difflib
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RENAMES = {"harness/src/bin/cjdiff.rs": "harness/src/bin/sbdiff.rs"}
SKIP_DIRS = ("upstream/", "corpus/")
# shared pipeline code the new target runs (tools/verify.sh -> anticheat, summarize (clippy, unsafe map), verimun-diff)
SHARED = ["verimun-diff/src", "verimun-diff/Cargo.toml", "tools/verify.sh", "tools/verify_anticheat.sh",
          "tools/summarize.py", "tools/unsafe_map.py"]
# the modules tools/verimun_diff_reuse.py counts as stb_image plug-in glue
GLUE = {"plugin.rs", "run.rs", "oracle.rs", "protocol.rs", "compare.rs", "corpus.rs", "rng.rs", "lib.rs"}


def nonblank(lines):
    return sum(1 for l in lines if l.strip())


def code_lines(text):
    return sum(1 for l in text.splitlines() if l.strip() and not l.strip().startswith("//"))


def git(*a):
    return subprocess.run(["git", "-C", str(ROOT), *a], capture_output=True, text=True, check=True).stdout


def main():
    new = sys.argv[1]
    base = sys.argv[sys.argv.index("--base") + 1] if "--base" in sys.argv else f"{new}-prereg"
    tnew, tstb = ROOT / "targets" / new, ROOT / "targets" / "stb_image"
    tracked = [l[len(f"targets/{new}/"):] for l in git("ls-files", f"targets/{new}").split()]
    rows, tot = [], {"unchanged": [0, 0], "modified": [0, 0], "new": [0, 0]}
    kept_in_modified = 0
    for rel in sorted(tracked):
        if rel.startswith(SKIP_DIRS) or rel == "translated_families.txt":
            continue
        a = (tnew / rel).read_text().splitlines()
        other = tstb / RENAMES.get(rel, rel)
        if other.is_file():
            b = other.read_text().splitlines()
            if a == b:
                status, kept = "unchanged", nonblank(a)
            else:
                sm = difflib.SequenceMatcher(None, b, a, autojunk=False)
                kept = sum(nonblank(a[m.b:m.b + m.size]) for m in sm.get_matching_blocks())
                status = "modified"
                kept_in_modified += kept
        else:
            status, kept = "new", 0
        tot[status][0] += 1
        tot[status][1] += nonblank(a)
        rows.append((rel, status, nonblank(a), kept, str(other.relative_to(ROOT)) if other.is_file() else "-"))
    print(f"target {new} vs stb_image (HEAD {git('rev-parse', '--short', 'HEAD').strip()}, base {base})")
    print(f"{'file':42} {'status':10} {'lines':>6} {'kept':>6}  counterpart")
    for r in rows:
        print(f"{r[0]:42} {r[1]:10} {r[2]:6d} {r[3]:6d}  {r[4]}")
    for k, (n, l) in tot.items():
        print(f"TARGET {k:9} files={n} lines={l}")
    print(f"TARGET lines kept verbatim inside modified files: {kept_in_modified}")
    sh_files, sh_lines, changed = 0, 0, []
    for s in SHARED:
        p = ROOT / s
        files = sorted(p.rglob("*")) if p.is_dir() else [p]
        for f in files:
            if f.is_file():
                sh_files += 1
                sh_lines += nonblank(f.read_text().splitlines())
        if git("diff", "--stat", base, "--", s).strip() or git("status", "--porcelain", "--", s).strip():
            changed.append(s)
    print(f"SHARED files={sh_files} lines={sh_lines} changed_since_base={changed or 'none'}")
    glue = {f.name: code_lines(f.read_text()) for f in (tnew / "harness/src").glob("*.rs") if f.name in GLUE}
    generic = sum(code_lines(f.read_text()) for f in (ROOT / "verimun-diff/src").rglob("*.rs"))
    print(f"GLUE {new} plug-in glue code lines={sum(glue.values())} ({', '.join(f'{k} {v}' for k, v in sorted(glue.items()))})")
    print(f"GLUE generic verimun-diff/src code lines={generic}")


if __name__ == "__main__":
    main()
