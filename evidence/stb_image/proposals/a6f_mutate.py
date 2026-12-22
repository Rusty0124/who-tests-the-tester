import sys
path, line, old, new = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
src = open(path).read()
lines = src.split(chr(10))
i = line - 1
if old not in lines[i]:
    sys.exit("NOT FOUND at %s:%d: %r in %r" % (path, line, old, lines[i]))
lines[i] = lines[i].replace(old, new, 1)
open(path, "w").write(chr(10).join(lines))
print("mutate %s:%d  %r -> %r" % (path, line, old, new))
