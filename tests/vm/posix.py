"""File system behaviour programs rely on. Usage: posix.py DIR"""
import errno, os, sqlite3, subprocess, sys

os.chdir(sys.argv[1])
os.umask(0o022)


def fails(e, f, *a):
    try:
        f(*a)
    except OSError as x:
        assert x.errno == e, f"{f.__name__}{a}: {x}"
    else:
        raise AssertionError(f"{f.__name__}{a} should fail")


def put(p, s):
    with open(p, "w") as f:
        f.write(s)


def get(p):
    with open(p) as f:
        return f.read()


put("a", "hello")
st = os.stat("a")
assert (st.st_uid, st.st_gid, st.st_mode & 0o777, st.st_size) == (os.getuid(), os.getgid(), 0o644, 5), st
# names
os.link("a", "b")
assert os.stat("a").st_nlink == 2
os.unlink("a")
assert get("b") == "hello"
os.chmod("b", 0o600)  # only reachable through its second name now
os.rename("b", "c")
fails(errno.ENOENT, os.stat, "b")
put("over", "old")
os.replace("c", "over")
assert get("over") == "hello"
os.symlink("over", "sym")
assert os.readlink("sym") == "over" and get("sym") == "hello"
os.utime("sym", (1, 2), follow_symlinks=False)
assert os.lstat("sym").st_mtime == 2 and os.stat("sym").st_mtime != 2
os.mkdir("d")
put("d/x", "1")
fails(errno.ENOTEMPTY, os.rmdir, "d")
fails(errno.EEXIST, os.mkdir, "d")
os.rename("d", "e")
assert get("e/x") == "1"
put("e/x", "2")
assert get("e/x") == "2"
fails(errno.EEXIST, os.open, "over", os.O_CREAT | os.O_EXCL)
os.mkfifo("fifo")
weird = "sp ace\n\"quote'\\ ünï\U0001f4be"
put(weird, "w")
assert weird in os.listdir(".") and get(weird) == "w"
fails(errno.ENAMETOOLONG, put, "n" * 256, "")
# deleted but still open
f = open("gone", "w+")
f.write("still here")
f.flush()
os.unlink("gone")
f.seek(0)
assert f.read() == "still here" and os.fstat(f.fileno()).st_size == 10 and os.fstat(f.fileno()).st_nlink == 0
os.fchmod(f.fileno(), 0o600)
os.ftruncate(f.fileno(), 3)
f.seek(0)
assert f.read() == "sti"
f.close()
# renamed while open
with open("r1", "w") as f:
    f.write("one")
    f.flush()
    os.rename("r1", "r2")
    f.write("two")
assert get("r2") == "onetwo"
# times, modes, sizes
os.utime("over", ns=(1_000_000_001, 2_000_000_002))
assert os.stat("over").st_mtime_ns == 2_000_000_002
os.chmod("over", 0o751)
assert os.stat("over").st_mode & 0o777 == 0o751
os.truncate("over", 1 << 20)
assert os.stat("over").st_size == 1 << 20
fd = os.open("sparse", os.O_RDWR | os.O_CREAT)
os.pwrite(fd, b"end", 1 << 30)
assert os.lseek(fd, 0, os.SEEK_DATA) > 0 and os.fstat(fd).st_blocks < 1000
os.posix_fallocate(fd, 0, 1 << 20)
os.close(fd)
fails(errno.EPERM, os.chown, "over", 0, 0)
# extended attributes, also after a listing said there are none
subprocess.run(["ls", "-l"], check=True, stdout=subprocess.DEVNULL)
fails(errno.ENODATA, os.getxattr, "r2", "user.k")
os.setxattr("r2", "user.k", b"v")
assert os.getxattr("r2", "user.k") == b"v" and os.listxattr("r2") == ["user.k"]
os.removexattr("r2", "user.k")
fails(errno.ENODATA, os.getxattr, "r2", "user.k")
# server-side copy
put("src", "x" * 3_000_000)
with open("src") as i, open("dst", "w") as o:
    n = 0
    while n < 3_000_000:
        n += os.copy_file_range(i.fileno(), o.fileno(), 3_000_000 - n)
assert get("dst") == get("src")
# big directory, deleted while it is being read
os.mkdir("many")
for i in range(3000):
    put(f"many/file-{i:05}", str(i))
assert len(os.listdir("many")) == 3000
assert sum(e.stat().st_size for e in os.scandir("many")) == sum(len(str(i)) for i in range(3000))
subprocess.run(["rm", "-r", "many"], check=True)
assert not os.path.exists("many")
# locks, a database and git
db = sqlite3.connect("test.db")
db.execute("create table t(i integer primary key, s text)")
for k in range(20):
    with db:
        db.executemany("insert into t(s) values(?)", [(str(j) * 50,) for j in range(200)])
assert db.execute("select count(*) from t").fetchone()[0] == 4000 and db.execute("pragma integrity_check").fetchone()[0] == "ok"
db.close()
git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", "repo", *a], check=True, capture_output=True)
os.mkdir("repo")
git("init", "-q")
for i in range(100):
    put(f"repo/{i}.txt", f"{i}\n" * 100)
git("add", ".")
git("commit", "-qm", "x")
git("gc", "-q")
git("fsck", "--strict")
assert git("status", "--porcelain").stdout == b""
put("prog.sh", "#!/bin/sh\necho ran\n")
os.chmod("prog.sh", 0o755)
assert subprocess.run(["./prog.sh"], capture_output=True).stdout == b"ran\n"
os.statvfs(".")
print("ok")
