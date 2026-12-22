#!/usr/bin/env python3
"""Run one command under an optional RLIMIT_AS cap and report wait4 rusage.

/usr/bin/time is not installed on this host; this writes the same peak-RSS
field (ru_maxrss, KiB on Linux) and user/system/wall times.
"""
import argparse, json, os, resource, signal, sys, time

ap = argparse.ArgumentParser()
ap.add_argument("--cap-mb", type=int, default=0)
ap.add_argument("--timeout", type=int, default=300)
ap.add_argument("--stdout", required=True)
ap.add_argument("--stderr", required=True)
ap.add_argument("command", nargs=argparse.REMAINDER)
a = ap.parse_args()
cmd = a.command
if cmd and cmd[0] == "--":
    cmd = cmd[1:]
if not cmd:
    sys.exit("no command")

t0 = time.monotonic()
pid = os.fork()
if pid == 0:
    fo = os.open(a.stdout, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o644)
    fe = os.open(a.stderr, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o644)
    os.dup2(fo, 1)
    os.dup2(fe, 2)
    if a.cap_mb > 0:
        n = a.cap_mb * 1024 * 1024
        resource.setrlimit(resource.RLIMIT_AS, (n, n))
    if a.timeout > 0:
        signal.alarm(a.timeout)
    try:
        os.execvp(cmd[0], cmd)
    except Exception as e:
        os.write(2, (str(e) + "\n").encode())
        os._exit(127)

_, status, ru = os.wait4(pid, 0)
wall = time.monotonic() - t0
if os.WIFEXITED(status):
    code, sig = os.WEXITSTATUS(status), 0
elif os.WIFSIGNALED(status):
    code, sig = -1, os.WTERMSIG(status)
else:
    code, sig = -1, 0
print(json.dumps({
    "command": cmd,
    "cap_mb": a.cap_mb,
    "timeout_s": a.timeout,
    "exit": code,
    "signal": sig,
    "maxrss_kib": ru.ru_maxrss,
    "user_s": round(ru.ru_utime, 6),
    "sys_s": round(ru.ru_stime, 6),
    "wall_s": round(wall, 6),
}))
