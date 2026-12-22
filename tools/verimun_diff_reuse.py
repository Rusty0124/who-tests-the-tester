#!/usr/bin/env python3
"""Reuse metric for the verimun-diff extraction: code lines that are generic (verimun-diff) vs stb_image-specific (harness).

Counts non-blank lines that are not pure `//` comments. Usage: python3 -I tools/verimun_diff_reuse.py [--rev REV]
With --rev, also counts the harness at that revision (the pre-extraction baseline) from git.
"""
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
HARNESS = "targets/stb_image/harness/src"
# stb_image modules that implement the plug-in boundary (wire format, worker kinds, comparison rule and hooks, facade)
GLUE = {"plugin.rs", "run.rs", "oracle.rs", "protocol.rs", "compare.rs", "corpus.rs", "rng.rs", "lib.rs"}
# the in-process Rust subject (request -> stb_image_core calls -> Outcome)
SUBJECT = {"subject.rs"}
# stb_image case generators (driver.rs is the command table), and the SIMD analysis
CASES = {"driver.rs", "cases.rs", "pnggen.rs", "jpeggen.rs", "internal.rs", "simd.rs"}


def code_lines(text):
    return sum(1 for l in text.splitlines() if l.strip() and not l.strip().startswith("//"))


def count_dir(rel):
    out = {}
    for p in sorted((ROOT / rel).rglob("*.rs")):
        out[str(p.relative_to(ROOT / rel))] = code_lines(p.read_text())
    return out


def count_rev(rev, rel):
    names = subprocess.run(["git", "-C", str(ROOT), "ls-tree", "-r", "--name-only", rev, rel],
                           capture_output=True, text=True, check=True).stdout.split()
    out = {}
    for n in names:
        if n.endswith(".rs"):
            txt = subprocess.run(["git", "-C", str(ROOT), "show", f"{rev}:{n}"],
                                 capture_output=True, text=True, check=True).stdout
            out[n[len(rel) + 1:]] = code_lines(txt)
    return out


def main():
    generic = count_dir("verimun-diff/src")
    generic_tests = count_dir("verimun-diff/tests")
    h = count_dir(HARNESS)
    glue = sum(v for k, v in h.items() if k in GLUE)
    cases = sum(v for k, v in h.items() if k in CASES)
    subj = sum(v for k, v in h.items() if k in SUBJECT)
    bins = sum(v for k, v in h.items() if k.startswith("bin/"))
    other = sum(h.values()) - glue - subj - cases - bins
    g = sum(generic.values())
    print(f"generic verimun-diff/src           {g:6d}  ({', '.join(f'{k} {v}' for k, v in generic.items())})")
    print(f"generic verimun-diff/tests (mock)  {sum(generic_tests.values()):6d}")
    print(f"stb_image plug-in glue         {glue:6d}  ({', '.join(f'{k} {v}' for k, v in h.items() if k in GLUE)})")
    print(f"stb_image in-process subject   {subj:6d}")
    print(f"stb_image case generators      {cases:6d}  ({', '.join(f'{k} {v}' for k, v in h.items() if k in CASES)})")
    print(f"stb_image sbdiff CLI           {bins:6d}")
    if other:
        print(f"stb_image other                {other:6d}")
    spec = glue + subj + cases + bins + other
    print(f"generic share of differential code: {g}/{g + spec} = {100 * g / (g + spec):.1f} %")
    print(f"generic vs plug-in glue (what a second target writes besides its subject adapter and generators): {g} vs {glue}")
    if "--rev" in sys.argv:
        rev = sys.argv[sys.argv.index("--rev") + 1]
        before = count_rev(rev, HARNESS)
        print(f"harness at {rev}: {sum(before.values())} code lines; now {sum(h.values())} (+ {g} generic in verimun-diff)")


if __name__ == "__main__":
    main()
