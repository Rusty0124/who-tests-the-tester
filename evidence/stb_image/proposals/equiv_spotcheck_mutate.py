#!/usr/bin/env python3
# Equivalence spot-check: apply / restore the three mutants, each with a check
# that the named line and column really holds the expected token first.
#   usage: equiv_spotcheck_mutate.py apply   --which jpeg98|info30|info392 [--which ...]
#          equiv_spotcheck_mutate.py restore --which all
#          equiv_spotcheck_mutate.py show
# Scratch tree defaults to /home/l/.cache/equiv-spotcheck, pristine copies to
# <scratch>/probe/pristine. Exit status 3 means the token check failed (nothing
# was written); exit status 0 means the requested files were rewritten.
import argparse
import os
import shutil
import sys

SCRATCH = os.environ.get("SPOTCHECK_SCRATCH", "/home/l/.cache/equiv-spotcheck")

# name -> (relative path, pristine basename, 1-based line, 1-based column, token, replacement)
MUTANTS = {
    "jpeg98": ("targets/stb_image/core/src/jpeg.rs", "jpeg.rs", 98, 21, "<", "=="),
    "info30": ("targets/stb_image/core/src/info.rs", "info.rs", 30, 29, "<<", ">>"),
    "info392": ("targets/stb_image/core/src/info.rs", "info.rs", 392, 17, ">", "=="),
    # sensitivity control (NOT one of the three E mutants): A6c row 16, classed K.
    # It sits in the same 16-line function as info30 and is observable through comp,
    # so it proves the probe inputs really reach bmp_set_mask_defaults and that the
    # differential is sensitive to an observable change there.
    "bmp_ctrl": ("targets/stb_image/core/src/info.rs", "info.rs", 37, 31, "<<", ">>"),
}


def apply_one(name):
    rel, pristine, line, col, token, repl = MUTANTS[name]
    src = os.path.join(SCRATCH, "probe/pristine", pristine)
    dst = os.path.join(SCRATCH, rel)
    with open(src, "rb") as f:
        lines = f.read().split(b"\n")
    idx = line - 1
    if idx >= len(lines):
        print("FAIL", name, "line", line, "past end of file")
        return False
    raw = lines[idx]
    at = col - 1
    have = raw[at:at + len(token.encode())].decode("ascii", "replace")
    context = raw.decode("ascii", "replace")
    if have != token:
        print("FAIL", name, "expected token", repr(token), "at line", line, "col", col)
        print("     line reads:", repr(context))
        print("     found instead:", repr(have))
        return False
    if token == "<":
        assert raw[at:at + 2] != b"<<", "refusing: found a shift, not the comparison"
    lines[idx] = raw[:at] + repl.encode() + raw[at + len(token):]
    with open(dst, "wb") as f:
        f.write(b"\n".join(lines))
    after = lines[idx].decode("ascii", "replace")
    print("APPLIED", name, "->", rel, "line", line, "col", col)
    print("  before:", context)
    print("  after :", after)
    return True


def restore_one(name):
    rel, pristine, line, col, token, repl = MUTANTS[name]
    src = os.path.join(SCRATCH, "probe/pristine", pristine)
    dst = os.path.join(SCRATCH, rel)
    shutil.copyfile(src, dst)
    print("RESTORED", name, "->", rel, "from", src)
    return True


def show():
    for name, (rel, pristine, line, col, token, repl) in MUTANTS.items():
        with open(os.path.join(SCRATCH, rel), "rb") as f:
            lines = f.read().split(b"\n")
        print(name, rel, "line", line, "col", col, "token", repr(token))
        print("   ", repr(lines[line - 1].decode("ascii", "replace")))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("action", choices=["apply", "restore", "show"])
    ap.add_argument("--which", action="append", default=[])
    a = ap.parse_args()
    if a.action == "show":
        show()
        return 0
    names = a.which
    if names == ["all"] or names == []:
        names = list(MUTANTS.keys())
    ok = True
    for n in names:
        if n not in MUTANTS:
            print("unknown mutant", n)
            return 4
        ok = (restore_one(n) if a.action == "restore" else apply_one(n)) and ok
    return 0 if ok else 3


if __name__ == "__main__":
    sys.exit(main())
