"""Random reads, writes, truncates, appends, mmaps and reopens on one file,
compared with a copy in memory after every read. Usage: fsx.py FILE SEED SECONDS"""
import mmap, os, random, sys, time

path, seed, secs = sys.argv[1], int(sys.argv[2]), float(sys.argv[3])
r = random.Random(seed)
MAX = 3 << 20
model = bytearray()
open(path, "wb").close()
fd = os.open(path, os.O_RDWR)
end, n = time.time() + secs, 0


def check(off, got, want):
    if got != want:
        i = next((i for i, (a, b) in enumerate(zip(got, want)) if a != b), min(len(got), len(want)))
        sys.exit(f"seed {seed} op {n}: mismatch at {off + i} (got {len(got)} bytes, want {len(want)})")


while time.time() < end:
    n += 1
    op = r.choices(["write", "read", "trunc", "append", "mmapw", "mmapr", "reopen", "fsync", "other", "stat"], [30, 30, 4, 8, 6, 6, 5, 1, 8, 6])[0]
    off, size = r.randrange(MAX), int(2 ** r.uniform(0, 19))
    if op == "write":
        d = r.randbytes(size)
        os.pwrite(fd, d, off)
        if len(model) < off:
            model.extend(bytes(off - len(model)))
        model[off:off + size] = d
    elif op == "read":
        check(off, os.pread(fd, size, off), bytes(model[off:off + size]))
    elif op == "trunc":
        os.ftruncate(fd, off)
        del model[off:]
        model.extend(bytes(off - len(model)))
    elif op == "append" and len(model) < MAX:
        d = r.randbytes(size)
        with open(path, "ab", buffering=0) as f:
            f.write(d)
        model.extend(d)
    elif op in ("mmapw", "mmapr") and model:
        off = r.randrange(len(model))
        size = min(size, len(model) - off)
        with mmap.mmap(fd, len(model)) as m:
            if op == "mmapw":
                d = r.randbytes(size)
                m[off:off + size] = d
                model[off:off + size] = d
            else:
                check(off, m[off:off + size], bytes(model[off:off + size]))
    elif op == "reopen":
        os.close(fd)
        fd = os.open(path, os.O_RDWR)
    elif op == "fsync":
        os.fsync(fd)
    elif op == "other":  # a second, read-only handle, reading forward
        with open(path, "rb") as f:
            f.seek(off)
            for _ in range(4):
                p = f.tell()
                check(p, f.read(size), bytes(model[p:p + size]))
    elif op == "stat":
        if os.stat(path).st_size != len(model):
            sys.exit(f"seed {seed} op {n}: size {os.stat(path).st_size}, want {len(model)}")
os.close(fd)
with open(path, "rb") as f:
    check(0, f.read(), bytes(model))
print(n, "operations")
