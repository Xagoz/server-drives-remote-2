"""Two throwaway virtual machines, booted from this computer's own kernel and
/usr (shared read-only). No root, no downloads, nothing installed: everything
lives in a temporary directory and in the VMs' RAM.

  laptop   user alice (uid 1000), runs remotedisk
  desktop  user bob (uid 1001), has the disks; its firewall only lets ssh in
"""
import base64, ctypes, json, os, platform, shutil, socket, struct, subprocess, threading, time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.dirname(os.path.abspath(__file__))
KVER = platform.release()
LIBC = ctypes.CDLL(None)
PASSWORD = {"alice": "alice-pw", "bob": "bob-pw"}


def run(*a, **k):
    return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout


def which(p):
    return os.path.realpath(shutil.which(p) or f"/usr/bin/{p}")


def build_initramfs(tmp):
    """Just enough to mount /usr over 9p; the real init is guest.sh."""
    d = f"{tmp}/initramfs"
    for x in ("usr/bin", "usr/lib", "proc", "dev", "sys", "root", "mods"):
        os.makedirs(f"{d}/{x}")
    for l, t in (("bin", "usr/bin"), ("sbin", "usr/bin"), ("lib", "usr/lib"), ("lib64", "usr/lib"), ("usr/lib64", "lib"), ("usr/sbin", "bin")):
        os.symlink(t, f"{d}/{l}")
    libs = set()
    for b in ("bash", "mount", "mkdir", "ln", "cp", "kmod", "switch_root"):
        p = which(b)
        shutil.copy(p, f"{d}/usr/bin/{b}")
        os.chmod(f"{d}/usr/bin/{b}", 0o755)
        libs |= {w for l in run("ldd", p).splitlines() for w in l.split() if w.startswith("/")}
    os.symlink("kmod", f"{d}/usr/bin/insmod")
    for l in libs:
        shutil.copy(os.path.realpath(l), f"{d}/usr/lib/{os.path.basename(l)}")
    order = []
    for m in ("9pnet_virtio", "9p"):
        for l in run("modprobe", "-S", KVER, "--show-depends", m).splitlines():
            if l.startswith("insmod") and l.split()[1] not in order:
                order.append(l.split()[1])
    with open(f"{d}/mods/list", "w") as f:
        for m in order:
            n = os.path.basename(m)
            if n.endswith(".zst"):
                n = n[:-4]
                run("zstd", "-dqf", m, "-o", f"{d}/mods/{n}")
            else:
                shutil.copy(m, f"{d}/mods/{n}")
            f.write(n + "\n")
    with open(f"{d}/init", "w") as f:
        f.write("""#!/bin/bash
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev
while read m; do insmod /mods/$m; done < /mods/list
mount -t tmpfs -o mode=755 root /root
mkdir -p /root/{usr,etc,proc,sys,dev,run,tmp,var/tmp,var/empty,home,mnt,srv,opt/remotedisk,seed}
o=trans=virtio,version=9p2000.L,ro,msize=512000
mount -t 9p -o $o,cache=loose usr /root/usr
mount -t 9p -o $o build /root/opt/remotedisk
mount -t 9p -o $o seed /root/seed
mkdir -p /root/run /run
for l in bin sbin; do ln -s usr/bin /root/$l; done
for l in lib lib64; do ln -s usr/lib /root/$l; done
cp /root/seed/guest.sh /root/init
exec switch_root /root /bin/bash /init
""")
    os.chmod(f"{d}/init", 0o755)
    out = f"{tmp}/initramfs.img"
    subprocess.run(f"cd {d} && find . | cpio -o -H newc -R 0:0 --quiet > {out}", shell=True, check=True)
    return out


def mkfat(path, mb, label):
    """Format a FAT16 image (so the tests do not need dosfstools)."""
    spc, secs = 8, mb * 2048
    spf = (secs // spc // 256) + 1
    boot = struct.pack("<3s8sHBHBHHBHHHLL", b"\xeb\x3c\x90", b"REMOTEDK", 512, spc, 1, 2, 512, 0, 0xF8, spf, 63, 255, 0, secs)
    boot += struct.pack("<BBBL11s8s", 0x80, 0, 0x29, 0x12345678, label.ljust(11).encode(), b"FAT16   ")
    with open(path, "wb") as f:
        f.truncate(mb << 20)
        f.write(boot.ljust(510, b"\0") + b"\x55\xaa")
        for i in range(2):
            f.seek((1 + i * spf) * 512)
            f.write(b"\xf8\xff\xff\xff")
        f.seek((1 + 2 * spf) * 512)
        f.write(label.ljust(11).encode() + b"\x08")


class Result:
    def __init__(self, r):
        self.rc, self.out = r["rc"], base64.b64decode(r["out"]).decode(errors="replace")

    def __repr__(self):
        return f"exit code {self.rc}:\n{self.out}"


class VM:
    def __init__(self, name, tmp, initrd, net, disks=(), mem=1024, init="simple"):
        self.name, self.lock, self.wait, self.n = name, threading.Lock(), {0: [threading.Event(), None]}, 0
        sock = f"{tmp}/{name}.sock"
        accel = ["-accel", "kvm", "-cpu", "host"] if os.access("/dev/kvm", os.W_OK) else ["-accel", "tcg", "-cpu", "max"]
        share = lambda p, t: ["-virtfs", f"local,path={p},mount_tag={t},security_model=none,readonly=on,multidevs=remap"]
        kernel = next(k for k in (f"/usr/lib/modules/{KVER}/vmlinuz", f"/boot/vmlinuz-{KVER}", "/boot/vmlinuz-linux") if os.access(k, os.R_OK))
        cmd = ["qemu-system-x86_64", "-M", "q35", *accel, "-m", str(mem), "-smp", "2", "-nodefaults", "-display", "none", "-no-reboot",
               "-kernel", kernel, "-initrd", initrd, "-append", f"console=ttyS0 quiet loglevel=4 panic=-1 vminit={init} vmname={name}",
               "-serial", f"file:{tmp}/{name}.log", *share("/usr", "usr"), *share(f"{ROOT}/build", "build"), *share(f"{tmp}/seed", "seed"),
               "-netdev", net, "-device", f"virtio-net-pci,netdev=n,mac=52:54:00:00:00:{'01' if name == 'laptop' else '02'}",
               "-device", "virtio-serial-pci", "-chardev", f"socket,id=c,path={sock},server=on,wait=off", "-device", "virtserialport,chardev=c,name=agent"]
        for i, d in enumerate(disks):
            cmd += ["-drive", f"file={d},format=raw,if=none,id=d{i},cache=unsafe,discard=unmap", "-device", f"virtio-blk-pci,drive=d{i},serial=disk{i}"]
        self.log = f"{tmp}/{name}.log"
        self.proc = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stderr=open(f"{tmp}/{name}.qemu", "w"),
                                     preexec_fn=lambda: LIBC.prctl(1, 9))  # never outlive the tests
        for _ in range(200):
            if os.path.exists(sock):
                break
            time.sleep(0.05)
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(sock)
        threading.Thread(target=self._reader, daemon=True).start()

    def _reader(self):
        for l in self.sock.makefile("r"):
            try:
                m = json.loads(l)
            except ValueError:
                continue
            e = self.wait.get(m["id"])
            if e:
                e[1] = m
                e[0].set()

    def start(self, cmd, user="root", stdin="", pty=None, timeout=25):
        """Run a shell command. pty = [(expected text, reply), ...] gives it a terminal."""
        with self.lock:
            self.n += 1
            i = self.n
            self.wait[i] = [threading.Event(), None]
            self.sock.sendall((json.dumps({"id": i, "cmd": cmd, "user": user, "stdin": stdin, "pty": pty, "timeout": timeout}) + "\n").encode())
        return i

    def finish(self, i, timeout=25):
        e = self.wait[i]
        end = time.time() + timeout + 5
        while not e[0].wait(0.5):
            if time.time() > end or self.proc.poll() is not None:
                raise AssertionError(f"{self.name}: no answer from the VM")
        return Result(e[1])

    def sh(self, cmd, user="root", ok=True, timeout=25, **k):
        r = self.finish(self.start(cmd, user, timeout=timeout, **k), timeout)
        if ok and r.rc != 0:
            raise AssertionError(f"{self.name} ({user}): {cmd}\n{r}")
        return r if ok is None or not ok else r.out

    def boot_wait(self, timeout=60):
        e = self.wait[0]
        end = time.time() + timeout
        while not e[0].wait(0.1) and time.time() < end and self.proc.poll() is None:
            pass
        if not e[0].is_set():
            raise RuntimeError(f"{self.name} did not boot:\n" + open(self.log, errors="replace").read()[-3000:] + open(self.log.replace(".log", ".qemu")).read())

    def kill(self):
        self.proc.kill()
        self.proc.wait()


MIB = 1 << 20
# What a pair of VMs may come to use, and what the rest of the computer keeps.
PAIR_MIB, SPARE_MIB = 2 * 1024 + 300, 1536


def memory_headroom():
    """MiB that are free even after every running test VM has grown to its full size."""
    avail = int(next(l for l in open("/proc/meminfo") if l.startswith("MemAvailable")).split()[1]) // 1024
    owed = 0
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            argv = open(f"/proc/{pid}/cmdline", "rb").read().split(b"\0")
            if not argv[0].endswith(b"qemu-system-x86_64") or b"-m" not in argv:
                continue
            size = int(argv[argv.index(b"-m") + 1])
            rss = int(next(l for l in open(f"/proc/{pid}/status") if l.startswith("VmRSS")).split()[1]) // 1024
            owed += max(0, size - rss)
        except (OSError, ValueError, StopIteration, IndexError):
            pass  # gone meanwhile
    return avail - owed


def reserve_memory(wait=180):
    """Wait until a pair of VMs fits, so that tests never push the computer into
    the out-of-memory killer. Returns the lock to hold until the VMs have booted."""
    import fcntl
    lock = open(f"/tmp/remotedisk-vmtest-{os.getuid()}.lock", "w")
    fcntl.flock(lock, fcntl.LOCK_EX)  # one check and boot at a time, across runs
    end = time.time() + wait
    while (h := memory_headroom()) < PAIR_MIB + SPARE_MIB:
        if time.time() > end:
            lock.close()
            raise RuntimeError(f"Not enough free memory for two more VMs: {h} MiB would be left, {PAIR_MIB + SPARE_MIB} needed. Use a smaller -j or close something.")
        time.sleep(2)
    return lock


class Lab:
    def __init__(self, tmp, systemd=False):
        self.tmp = tmp
        self._mem = reserve_memory()
        seed = f"{tmp}/seed"
        os.makedirs(seed)
        for f in ("guest.sh", "agent.py", "fsx.py", "posix.py"):
            shutil.copy(f"{HERE}/{f}", seed)
        for f in ("install.sh", "update.sh", "README.md"):
            shutil.copy(f"{ROOT}/{f}", seed)
        shutil.copytree(f"{ROOT}/contrib", f"{seed}/contrib")
        for k in ("host", "user"):
            run("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", f"{seed}/{k}")
        with open(f"{seed}/shadow", "w") as f:
            f.write("root:!::::::\ncarol:!::::::\n")
            for u, p in PASSWORD.items():
                f.write(f"{u}:{run('openssl', 'passwd', '-6', p).strip()}:20000::::::\n")
        for f in os.listdir(seed):
            if os.path.isfile(f"{seed}/{f}"):
                os.chmod(f"{seed}/{f}", 0o644)
        self.disks = [f"{tmp}/{n}.img" for n in ("data", "media", "stick", "swap")]
        data, media, stick, swap = self.disks
        for d, mb, label, owner in ((data, 3072, "DATA", "1001:1001"), (media, 512, "MEDIA", "1001:1001")):
            with open(d, "wb") as f:
                f.truncate(mb << 20)
            run("mkfs.ext4", "-q", "-L", label, "-E", f"root_owner={owner}", d)
        mkfat(stick, 64, "STICK")
        with open(swap, "wb") as f:
            f.truncate(64 << 20)
        run("mkswap", swap)
        initrd = build_initramfs(tmp)
        init = "systemd" if systemd else "simple"
        net = f"{tmp}/net.sock"
        self.desktop = VM("desktop", tmp, initrd, f"stream,id=n,server=on,addr.type=unix,addr.path={net}", self.disks, init=init)
        self.laptop = VM("laptop", tmp, initrd, f"stream,id=n,server=off,addr.type=unix,addr.path={net}", init=init)
        try:
            self.desktop.boot_wait()
            self.laptop.boot_wait()
        except BaseException:
            self._mem.close()
            self.close()
            raise
        self._mem.close()  # running VMs are counted from now on

    def close(self):
        self.desktop.kill()
        self.laptop.kill()
