#!/usr/bin/env python3
"""Tests remotedisk in pairs of virtual machines (see vm.py).

  run.py [-j N] [-k] [-x] [GROUP or TEST ...]     -k keeps the logs
"""
import argparse, os, re, shlex, shutil, sys, tempfile, threading, time, traceback
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import vm

GROUPS = {}
SUDO_BOB = ("sudo password on", "bob-pw\n")
SUDO_ALICE = ("sudo password on THIS computer", "alice-pw\n")


def test(group):
    def deco(f):
        GROUPS.setdefault(group, []).append(f)
        return f
    return deco


class T:
    """What a test gets: both machines and some shortcuts."""

    def __init__(self, lab):
        self.lab, self.L, self.D = lab, lab.laptop, lab.desktop

    def a(self, cmd, **k):  # as alice on the laptop
        return self.L.sh(cmd, user="alice", **k)

    def b(self, cmd, **k):  # as bob on the desktop
        return self.D.sh(cmd, user="bob", **k)

    def mount(self, args, sudo=False, **k):
        pty = [SUDO_BOB] if sudo else None
        if "--exclusive" in args:
            pty = [SUDO_BOB, SUDO_ALICE]
        return self.a(f"remotedisk mount {args}", pty=pty, **k)

    def fails(self, vmsh, cmd, *want, **k):
        r = vmsh(cmd, ok=False, **k)
        assert r.rc != 0, f"should have failed: {cmd}\n{r}"
        for w in want:
            assert w in r.out, f"“{w}” is missing from the message of: {cmd}\n{r}"
        return r.out

    def state(self):
        return self.a("remotedisk status")

    def until(self, f, secs=30, what="condition"):
        end = time.time() + secs
        while time.time() < end:
            if f():
                return
            time.sleep(0.1)
        raise AssertionError(f"timed out waiting for {what}\n{self.state()}")

    def net(self, up):
        self.L.sh(f"ip link set $(cat /run/nic) {'up' if up else 'down'}")

    def delay(self, ms=0, mbit=0):
        for m in (self.L, self.D):
            m.sh("tc qdisc del dev $(cat /run/nic) root 2>/dev/null; true")
            if ms or mbit:
                m.sh(f"modprobe sch_netem; tc qdisc add dev $(cat /run/nic) root netem delay {ms / 2}ms limit 100000" + (f" rate {mbit}mbit" if mbit else ""))

    def clean(self):
        """After every test, neither machine may have anything left over."""
        if getattr(self.lab, "installed", False):
            return  # the services are supposed to be there
        self.until(lambda: self.D.sh("pgrep -f 'helper-[0-9a-f]'", ok=False).rc != 0, 10, "the remote helper to end")
        left = {
            "remote files": self.b("ls -A ~/.cache/remotedisk 2>/dev/null; true"),
            "remote sockets": self.D.sh("grep remotedisk /proc/net/unix; true"),
            "local mounts": self.L.sh("grep -E 'fuse.remotedisk|nbd' /proc/mounts; true"),
            # Whole names: kernel threads have names like vmap_drain_helpers.
            "local processes": self.L.sh("pgrep -a -x 'remotedisk|ssh|helper-[a-z0-9_]+'; true"),
            "local files": self.a("ls -A $XDG_RUNTIME_DIR/remotedisk ~/remotedisk 2>/dev/null; true").replace("/run/user/1000/remotedisk:", ""),
            "mount points": self.a("ls -d ~/? 2>/dev/null; true"),
            "nbd devices": self.L.sh("cat /sys/block/nbd*/pid 2>/dev/null; ls /sys/block/nbd*/holders /run/remotedisk-nbd 2>/dev/null | grep -v -e '^/' -e '^$'; true"),
            "firewalled connection attempts": self.D.sh("nft list counter inet fw rejected | grep 'packets [1-9]'; true"),
            "open ports": self.D.sh("ss -Htlnu | grep -v ':22 '; true") + self.L.sh("ss -Htlnu; true"),
        }
        bad = {k: v for k, v in left.items() if v.strip()}
        assert not bad, "left behind: " + "\n".join(f"{k}: {v}" for k, v in bad.items())


# ---------------------------------------------------------------- shared mode

@test("shared")
def mounted_disk_needs_no_sudo_and_maps_users(t):
    t.D.sh("""cd /srv/media; rm -rf p; mkdir p; cd p
        echo mine > bob; chown bob:bob bob; chmod 600 bob
        echo c > carol; chown carol:carol carol; chmod 600 carol
        echo r > root; chmod 600 root
        echo g > group; chown root:media group; chmod 660 group
        mkdir rootdir; echo x > rootdir/f; chown bob:bob .""")
    out = t.a("remotedisk mount desk MEDIA").splitlines()[-1].strip()
    assert out == "/home/alice/remotedisk/desk-MEDIA", out
    m = out + "/p"
    assert t.a(f"cd {m}; stat -c '%n %u %g' bob carol root").split() == "bob 1000 1000 carol 1001 1001 root 0 0".split()
    assert t.a(f"cat {m}/bob") == "mine\n"
    t.fails(t.a, f"cat {m}/carol", "Permission denied")
    t.fails(t.a, f"cat {m}/root", "Permission denied")
    t.fails(t.a, f"touch {m}/rootdir/new", "Permission denied")
    t.fails(t.a, f"rm -f {m}/rootdir/f", "Permission denied")
    t.a(f"echo more >> {m}/group")  # bob may, through his group
    t.a(f"echo new > {m}/new; mkdir {m}/dir; test -w {m}/new; test ! -w {m}/rootdir")
    assert t.D.sh("cd /srv/media/p; stat -c '%U:%G' new dir; cat group").split() == ["bob:bob", "bob:bob", "g", "more"]
    t.a("remotedisk unmount ~/remotedisk/desk-MEDIA")
    assert "noatime" in t.D.sh("grep media /proc/mounts")


@test("shared")
def behaves_like_a_file_system(t):
    t.b("mkdir -p /srv/media/posix")
    t.a("mkdir ~/m; remotedisk mount desk MEDIA ~/m")
    t.a("timeout -s ABRT 55 python3 -X faulthandler /seed/posix.py ~/m/posix", timeout=60)
    t.b("cd /srv/media/posix && git -C repo fsck --strict && test $(stat -c %s src) = 3000000 && rm -rf /srv/media/posix")
    t.a("remotedisk unmount ~/m && test -d ~/m && rmdir ~/m  # it was there before")


@test("shared")
def random_operations_match_a_model(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.b("mkdir -p /srv/media/x")
    jobs = [t.L.start(f"python3 /seed/fsx.py ~/m/x/f{i} {i} 12", user="alice") for i in range(4)]
    for j in jobs:
        r = t.L.finish(j)
        assert r.rc == 0, r
    # What the other machine has must be the same, not just what we see.
    assert t.a("cd ~/m/x; sha256sum *") == t.b("cd /srv/media/x; sha256sum *; rm -r ../x")
    t.a("remotedisk unmount ~/m")


@test("shared2")
def both_sides_see_each_others_changes(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.b("mkdir /srv/media/s; echo 1 > /srv/media/s/f")
    assert t.a("cat ~/m/s/f") == "1\n"
    t.b("echo 22 > /srv/media/s/f; echo n > /srv/media/s/new; mv /srv/media/s /srv/media/s2")
    time.sleep(1.1)
    assert t.a("cat ~/m/s2/f ~/m/s2/new; ls ~/m/s2").split() == ["22", "n", "f", "new"]
    t.fails(t.a, "ls ~/m/s", "No such file")
    # replaced by a different file with the same name while we have it cached
    t.b("cd /srv/media/s2; echo replaced > x; mv x f")
    time.sleep(1.1)
    assert t.a("cat ~/m/s2/f; chmod 640 ~/m/s2/f") == "replaced\n"
    # following a log that grows on the other side
    t.b("echo l0 > /srv/media/s2/log")
    j = t.L.start("timeout 4 tail -n +1 -f ~/m/s2/log", user="alice", timeout=10)
    t.b("for i in 1 2 3 4 5; do sleep .3; echo l$i >> /srv/media/s2/log; done")
    out = t.L.finish(j).out.split()
    assert out == ["l0", "l1", "l2", "l3", "l4", "l5"], out
    # ours is there as soon as the file is closed
    t.a("echo ours > ~/m/s2/o")
    assert t.b("cat /srv/media/s2/o; rm -r /srv/media/s2") == "ours\n"
    t.a("remotedisk unmount ~/m")


@test("shared2")
def full_disk_is_reported(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.b("mkdir /srv/media/full")
    t.fails(t.a, "dd if=/dev/zero of=~/m/full/z bs=1M count=600", "No space left")
    t.fails(t.a, "cp /dev/zero ~/m/full/z2", "No space left")
    t.fails(t.a, "cd ~/m; remotedisk unmount ~/m; exit $?", "still in use", "bash")
    t.b("rm -r /srv/media/full")
    t.a("umount ~/m; remotedisk unmount ~/m || remotedisk status | grep Nothing")  # both ways at once


@test("shared2")
def unmounted_disk_is_mounted_privately(t):
    t.fails(t.a, "remotedisk mount desk DATA", "try again", pty=[("password on desk", "wrong\n")] + [("password on desk", "wrong\n")] * 2)
    t.mount("desk DATA ~/d", sudo=True)
    t.a("cp -r /usr/share/pam* ~/d/ 2>/dev/null; dd if=/dev/urandom of=~/d/big bs=1M count=64 2>/dev/null; sha256sum < ~/d/big > ~/sum")
    assert "vda" not in t.D.sh("cat /proc/mounts")  # invisible, but still protected:
    t.fails(t.D.sh, "mkfs.ext4 -F /dev/vda", "in use")
    # The other desktop may still mount it: same kernel, so this is safe.
    t.D.sh("mkdir -p /mnt/also; mount /dev/vda /mnt/also; sha256sum < /mnt/also/big > /tmp/sum; umount /mnt/also")
    assert t.a("cat ~/sum") == t.D.sh("cat /tmp/sum")
    t.a("remotedisk unmount ~/d")
    t.D.sh("e2fsck -fn /dev/vda")


@test("shared2")
def fat_stick_belongs_to_the_user(t):
    t.mount("desk STICK ~/s", sudo=True)
    t.a("echo hi > ~/s/File.txt; mkdir ~/s/dir; mv ~/s/File.txt ~/s/dir/; cat ~/s/dir/File.txt")
    assert t.a("stat -c '%u %g' ~/s/dir/File.txt") == "1000 1000\n"
    t.a("remotedisk unmount ~/s")
    assert t.D.sh("mount -o ro /dev/vdc /mnt; cat /mnt/dir/File.txt; umount /mnt") == "hi\n"


@test("shared2")
def folders_read_only_and_bad_arguments(t):
    t.b("echo x > ~/file")
    t.a("remotedisk mount --read-only bob@desktop:22 /home/bob ~/h")
    assert t.a("cat ~/h/file") == "x\n"
    t.fails(t.a, "echo y > ~/h/file", "Read-only")
    t.fails(t.a, "remotedisk mount desk /home/bob ~/h", "already mounted")
    t.fails(t.a, "remotedisk mount desk /home/bob /home/alice", "not empty")
    t.a("remotedisk unmount --all")
    t.fails(t.a, "remotedisk mount desk /nope", "No such file")
    t.fails(t.a, "remotedisk mount desk /dev/nope", "no disk")
    t.fails(t.a, "remotedisk mount desk NOPE", "labelled")
    t.fails(t.a, "remotedisk mount --exclusive desk /home/bob", "needs a disk")
    t.fails(t.a, "remotedisk list -oProxyCommand=touch\\ /tmp/pwned", "Unknown option")
    t.fails(t.a, "timeout 20 remotedisk list nobody@localhost", "refused")
    t.fails(t.a, "remotedisk mount desk MEDIA /etc/x", "Permission denied")


# ------------------------------------------------------------- exclusive mode

@test("exclusive")
def takes_the_disk_over_and_gives_it_back(t):
    t.D.sh("cd /srv/media; echo b > bobs; chown bob:bob bobs; chmod 600 bobs; echo c > carols; chown carol:carol carols; chmod 600 carols")
    before = t.D.sh("grep media /proc/mounts")
    t.fails(t.a, "remotedisk mount --exclusive desk MEDIA ~/e", "--unmount-remote")
    t.mount("--exclusive --unmount-remote desk MEDIA ~/e")
    assert "media" not in t.D.sh("cat /proc/mounts")
    # The remote kernel itself refuses to touch the disk now.
    t.fails(t.D.sh, "mount /dev/vdb /mnt", "/dev/vdb")
    t.fails(t.D.sh, "mkfs.ext4 -F /dev/vdb", "in use")
    assert t.a("cd ~/e; stat -c '%u %g' bobs carols").split() == ["1000", "1000", "1001", "1001"]
    assert t.a("cat ~/e/bobs") == "b\n"
    t.fails(t.a, "cat ~/e/carols", "Permission denied")
    t.a("mkdir ~/e/t; python3 /seed/posix.py ~/e/t; echo new > ~/e/new; dd if=/dev/urandom of=~/e/rnd bs=1M count=100 2>/dev/null; sha256sum < ~/e/rnd > ~/sum")
    t.a("remotedisk unmount ~/e")
    assert t.D.sh("grep media /proc/mounts") == before
    assert t.D.sh("cd /srv/media; stat -c %U:%G new t/over").split() == ["bob:bob"] * 2
    assert t.D.sh("sha256sum < /srv/media/rnd") == t.a("cat ~/sum")
    t.D.sh("cd /srv/media; rm -r t rnd new bobs carols; umount /srv/media; e2fsck -fn /dev/vdb; mount -o noatime /dev/vdb /srv/media")


@test("exclusive")
def stopping_it_saves_everything(t):
    # Logout or shutdown: unsaved writes reach the desktop before it ends.
    t.mount("--exclusive desk DATA ~/x")
    t.a("dd if=/dev/urandom of=~/x/rnd bs=1M count=64 status=none; sha256sum < ~/x/rnd > ~/sum")
    t.a("kill -TERM $(cat $XDG_RUNTIME_DIR/remotedisk/*/pid)")
    t.until(lambda: "Nothing is mounted" in t.state(), 60, "the unmount")
    assert t.D.sh("mount /dev/vda /mnt; sha256sum < /mnt/rnd; rm /mnt/rnd; umount /mnt") == t.a("cat ~/sum")


@test("exclusive")
def refuses_when_the_disk_is_busy(t):
    j = t.D.start("cd /srv/media; exec sleep 5", user="bob")
    time.sleep(0.3)
    out = t.mount("--exclusive --unmount-remote desk MEDIA ~/e", ok=False).out
    assert "Could not unmount /srv/media" in out and "sleep (pid" in out, out
    t.D.finish(j)
    assert "noatime" in t.D.sh("grep media /proc/mounts")
    assert "e" not in t.a("ls ~").split()


@test("exclusive")
def shared_and_exclusive_exclude_each_other(t):
    t.mount("desk DATA ~/d", sudo=True)
    out = t.mount("--exclusive desk DATA ~/e", ok=False).out
    assert "in use on the remote machine" in out, out
    t.a("echo fine > ~/d/still; remotedisk unmount ~/d")
    t.mount("--exclusive desk DATA ~/e")
    out = t.mount("desk DATA ~/d", sudo=True, ok=False).out
    assert "Could not mount /dev/vda" in out, out
    # unmounted by hand instead of with remotedisk
    t.L.sh("umount /home/alice/e")
    t.until(lambda: "Nothing" in t.state(), 15, "remotedisk to notice")
    t.D.sh("e2fsck -fn /dev/vda")


@test("exclusive")
def fat_and_failed_local_sudo(t):
    out = t.a("remotedisk mount --exclusive desk STICK ~/s", pty=[SUDO_BOB] + [("THIS computer", "bad\n")] * 3, ok=False)
    assert out.rc and "sudo" in out.out, out
    t.clean()
    t.mount("--exclusive desk STICK ~/s")
    t.a("echo hi > ~/s/a; test $(stat -c %u ~/s/a) = 1000; remotedisk unmount ~/s")
    assert t.D.sh("mount -o ro /dev/vdc /mnt; cat /mnt/a; umount /mnt") == "hi\n"


# ---------------------------------------------------------- broken connections

@test("network")
def shared_survives_a_dead_network(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.b("mkdir /srv/media/n; head -c 100M /dev/urandom > /srv/media/n/in")
    t.a("head -c 150M /dev/urandom > ~/src; exec 5> ~/m/n/held; echo held-open >&5; sleep 60 & echo", timeout=5)
    t.delay(10, 400)
    w = t.L.start("cp ~/src ~/m/n/out && cmp ~/src ~/m/n/out", user="alice", timeout=90)
    r = t.L.start("sha256sum < ~/m/n/in", user="alice", timeout=90)
    time.sleep(0.7)
    t.net(False)
    t.until(lambda: "reconnecting" in t.state(), 40, "the loss to be noticed")
    t.fails(t.a, "remotedisk unmount ~/m", "no connection")
    # Ctrl-C must work while there is no network.
    j = t.L.start("timeout -s INT 1 ls ~/m/n/nothere", user="alice", timeout=10)
    assert t.L.finish(j).rc == 124
    t.net(True)
    t.until(lambda: "connected" in t.state(), 40, "the connection to return")
    assert t.L.finish(w, 90).rc == 0
    assert t.L.finish(r, 90).out == t.b("sha256sum < /srv/media/n/in")
    t.delay()
    assert t.a("sha256sum < ~/src") == t.b("sha256sum < /srv/media/n/out")
    t.L.sh("pkill sleep; true")
    t.b("grep held-open /srv/media/n/held; rm -r /srv/media/n")
    t.a("remotedisk unmount ~/m; rm ~/src")


@test("network3")
def random_operations_while_the_connection_keeps_breaking(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.b("mkdir /srv/media/x")
    t.delay(4)
    jobs = [t.L.start(f"python3 /seed/fsx.py ~/m/x/f{i} {i + 100} 15", user="alice", timeout=60) for i in range(3)]
    for _ in range(8):
        time.sleep(1.5)
        t.D.sh("pkill -f '[s]shd(-session)?: bob'")
    for j in jobs:
        r = t.L.finish(j, 60)
        assert r.rc == 0, r
    n = int(t.a("grep -c 'connection lost' $XDG_RUNTIME_DIR/remotedisk/*/daemon.log"))
    assert n >= 5, f"only {n} interruptions"
    t.delay()
    assert t.a("cd ~/m/x; sha256sum *") == t.b("cd /srv/media/x; sha256sum *; rm -r ../x")
    t.a("remotedisk unmount ~/m")


@test("network2")
def exclusive_survives_a_killed_connection(t):
    t.mount("--exclusive desk DATA ~/e")
    w = t.L.start("head -c 300M /dev/urandom > ~/e/f; sync; sha256sum < ~/e/f > ~/sum", user="alice", timeout=80)
    for _ in range(4):
        time.sleep(0.4)
        t.D.sh("pkill -f '[s]shd(-session)?: bob'; true")
    assert t.L.finish(w, 80).rc == 0
    t.until(lambda: " connected" in t.state(), 20, "the connection to return")
    t.a("remotedisk unmount ~/e")
    t.D.sh("e2fsck -fn /dev/vda; mount /dev/vda /mnt")
    assert t.D.sh("sha256sum < /mnt/f; umount /mnt") == t.a("cat ~/sum")


@test("network2")
def crash_of_the_laptop_side(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.L.sh("pkill -9 -x remotedisk; pkill -9 -x ssh")
    assert "Nothing" in t.state()  # also cleans the dead mount up
    t.until(lambda: "disconnected" in t.a("remotedisk sessions desk"), 10, "the session to be listed")
    t.a("remotedisk sessions desk --stop all")
    t.clean()
    t.mount("--exclusive --unmount-remote desk MEDIA ~/e")
    t.L.sh("pkill -9 -x remotedisk; pkill -9 -x ssh")
    t.until(lambda: "nbd" not in t.L.sh("cat /proc/mounts"), 10, "the dead mount to go")
    t.state()
    t.a("remotedisk sessions desk --stop all")
    t.until(lambda: "media" in t.D.sh("cat /proc/mounts"), 10, "the disk to be mounted again")


@test("network2")
def forced_unmount_and_lost_session(t):
    t.a("remotedisk mount desk MEDIA ~/m")
    t.D.sh("pkill -9 -f 'helper-[0-9a-f]'")
    t.until(lambda: "lost" in t.state(), 20, "the loss to be noticed")
    t.fails(t.a, "ls ~/m", "Input/output error")
    r = t.a("remotedisk unmount ~/m", ok=False)
    assert "is unmounted, but" in r.out and "Nothing" in t.state(), r
    t.a("remotedisk mount desk MEDIA ~/m")
    t.net(False)
    t.until(lambda: "reconnecting" in t.state(), 40, "the loss to be noticed")
    r = t.a("remotedisk unmount --force ~/m", ok=False)
    assert "recent changes may be lost" in r.out, r
    t.net(True)
    t.until(lambda: t.L.sh("ping -c 1 -W 1 desktop", ok=None).rc == 0, 10, "the network")
    t.a("remotedisk sessions desk --stop all")


# ------------------------------------------------------------------ encrypted

LUKS_PW = "open sesame ü"


def luks_disk(t):
    """A locked LUKS volume on the desktop, holding a file of bob's. Returns its device."""
    return t.D.sh(f"""modprobe -a loop dm_crypt; truncate -s 64M /root/luks.img; d=$(losetup -f --show /root/luks.img)
k() {{ printf %s '{LUKS_PW}'; }}
k | cryptsetup luksFormat -q --type luks2 --pbkdf pbkdf2 --pbkdf-force-iterations 1000 --key-file=- $d
k | cryptsetup open --key-file=- $d setup; mkfs.ext4 -q -L SECRET /dev/mapper/setup
mount /dev/mapper/setup /mnt; echo hidden > /mnt/f; chown bob:bob /mnt /mnt/f; umount /mnt
cryptsetup close setup; udevadm settle; echo $d""", timeout=60).split()[-1]


def luks_locked_again(t, dev, new=None):
    """The volume is locked, and keeps what was written."""
    t.until(lambda: t.D.sh("ls /dev/mapper").split() == ["control"], 10, "the volume to be locked again")
    if new is not None:
        k = f"printf %s '{LUKS_PW}' | cryptsetup open --key-file=- {dev} check"
        assert t.D.sh(f"{k}; mount -o ro /dev/mapper/check /mnt; cat /mnt/g; umount /mnt; cryptsetup close check") == new
    t.D.sh(f"losetup -d {dev}; rm /root/luks.img")


@test("luks")
def encrypted_disk_shared(t):
    dev = luks_disk(t)
    out = t.a("remotedisk list desk")
    assert dev in out and "LUKS" in out, out
    pw = ("passphrase of", LUKS_PW + "\n")
    t.a(f"remotedisk mount desk {dev} ~/s", pty=[SUDO_BOB, ("passphrase of", "nope\n"), pw])
    assert t.a("cat ~/s/f; stat -c %u ~/s/f") == "hidden\n1000\n"
    t.a("echo new > ~/s/g")
    assert "mapper" not in t.D.sh("cat /proc/mounts")  # private to the session
    t.a("remotedisk unmount ~/s")
    luks_locked_again(t, dev, "new\n")


@test("luks")
def encrypted_disk_exclusive(t):
    dev = luks_disk(t)
    t.a(f"remotedisk mount --exclusive desk {dev} ~/e", pty=[SUDO_BOB, ("passphrase of", LUKS_PW + "\n"), SUDO_ALICE])
    assert t.a("cat ~/e/f; stat -c %u ~/e/f") == "hidden\n1000\n"
    t.a("echo new > ~/e/g; remotedisk unmount ~/e")
    luks_locked_again(t, dev, "new\n")


@test("luks")
def encrypted_disk_locked_after_a_crash(t):
    dev = luks_disk(t)
    t.fails(t.a, f"remotedisk mount desk {dev} ~/s", "Wrong passphrase", pty=[SUDO_BOB] + [("passphrase of", "nope\n")] * 3)
    assert t.D.sh("ls /dev/mapper").split() == ["control"]
    t.a(f"remotedisk mount desk {dev} ~/s", pty=[SUDO_BOB, ("passphrase of", LUKS_PW + "\n")])
    # Kill the session itself: the one in its own mount namespace.
    t.D.sh("me=$(readlink /proc/1/ns/mnt); for p in $(pgrep -f 'helper-[0-9a-f]'); do ns=$(readlink /proc/$p/ns/mnt) || continue; [ \"$ns\" = \"$me\" ] || kill -9 $p; done; true")
    t.until(lambda: "lost" in t.state(), 20, "the loss to be noticed")
    r = t.a("remotedisk unmount ~/s", ok=False)
    assert "is unmounted, but" in r.out, r
    t.fails(t.a, f"remotedisk mount --save desk {dev}", "cannot be mounted automatically")
    luks_locked_again(t, dev)


@test("luks")
def encrypted_disk_passed_on_locked(t):
    dev = luks_disk(t)
    t.fails(t.a, f"remotedisk mount --shared --locked desk {dev} ~/k", "exclusive")
    out = t.a(f"remotedisk mount --locked desk {dev} ~/k", pty=[SUDO_BOB, SUDO_ALICE])
    assert "still locked" in out, out
    nbd = nbd_of(out)
    # The desktop never saw the passphrase: nothing is unlocked there.
    assert t.D.sh("ls /dev/mapper").split() == ["control"]
    assert t.a(f"stat -c %U {nbd}") == "alice\n"
    # Unlocked and mounted here, outside remotedisk.
    k = f"modprobe dm_crypt; printf %s '{LUKS_PW}' | cryptsetup open --key-file=- {nbd} mine"
    assert t.L.sh(f"{k}; mount /dev/mapper/mine /mnt; cat /mnt/f; echo new > /mnt/g; umount /mnt") == "hidden\n"
    # Going away under an unlocked volume would lose data.
    t.fails(t.a, "remotedisk unmount ~/k", "still unlocked here")
    assert "exclusive" in t.state()
    t.L.sh("cryptsetup close mine")
    t.a("remotedisk unmount ~/k")
    assert t.L.sh(f"stat -c %U {nbd}").strip() == "root"
    luks_locked_again(t, dev, "new\n")


def stuck_nbd(t, dev):
    """A disk passed on locked, then unlocked and mounted here by hand."""
    out = t.a(f"remotedisk mount --locked desk {dev} ~/k", pty=[SUDO_BOB, SUDO_ALICE])
    nbd = nbd_of(out)
    t.L.sh(f"modprobe dm_crypt; printf %s '{LUKS_PW}' | cryptsetup open --key-file=- {nbd} mine; mount /dev/mapper/mine /mnt; echo before > /mnt/g; sync")
    return nbd


def recovered(t, nbd, out):
    """Nothing is left of the broken device here."""
    assert f"{nbd}: free again" in out, out
    assert t.L.sh("findmnt /mnt", ok=False).rc != 0
    assert "mine" not in t.L.sh("ls /dev/mapper")
    n = nbd.split("/")[-1]
    assert t.L.sh(f"ls /sys/block/{n}/holders; ls /run/remotedisk-nbd 2>/dev/null; stat -c %U {nbd}") == "root\n"
    assert "Nothing to recover" in t.a("remotedisk recover")


@test("luks")
def stuck_locked_disk_is_recovered(t):
    dev = luks_disk(t)
    nbd = stuck_nbd(t, dev)
    assert "Nothing to recover" in t.a("remotedisk recover")  # it works
    # Logout or shutdown: the background process is told to stop. It cannot
    # unmount properly while the volume is unlocked here, so it has to go.
    t.a("kill -TERM $(cat $XDG_RUNTIME_DIR/remotedisk/*/pid)")
    t.until(lambda: "Nothing is mounted" in t.state(), 30, "the mount to end")
    # Broken: the device under it is gone.
    assert t.L.sh("dd if=/dev/zero of=/mnt/h bs=4k count=1 oflag=direct status=none", ok=False).rc != 0
    # A new mount must not pick the broken device.
    out = t.a("remotedisk mount --exclusive desk DATA ~/x", pty=[SUDO_BOB, SUDO_ALICE])
    assert t.a("findmnt -n -o SOURCE ~/x").strip() != nbd, out
    t.a("remotedisk unmount ~/x")
    out = t.a("echo n | remotedisk recover", ok=False).out
    assert nbd in out and "/dev/mapper/mine on /mnt" in out and "from desk, for /home/alice/k" in out, out
    out = t.a("remotedisk recover --yes", pty=[SUDO_ALICE, SUDO_BOB])
    recovered(t, nbd, out)
    # It ended its session on the desktop itself, while stopping.
    assert "No sessions" in t.a("remotedisk sessions desk", pty=[SUDO_BOB])
    luks_locked_again(t, dev, None)


@test("luks")
def stuck_disk_after_a_crash(t):
    dev = luks_disk(t)
    nbd = stuck_nbd(t, dev)
    # Its session on the desktop keeps waiting for it, and holds the disk.
    t.a("kill -KILL $(cat $XDG_RUNTIME_DIR/remotedisk/*/pid)")
    t.until(lambda: "Nothing is mounted" in t.state(), 30, "the mount to end")
    assert "No sessions" not in t.a("remotedisk sessions desk", pty=[SUDO_BOB])
    out = t.a("remotedisk recover --yes", pty=[SUDO_ALICE, SUDO_BOB])
    recovered(t, nbd, out)
    assert "ended its session on desk" in out, out
    assert "No sessions" in t.a("remotedisk sessions desk", pty=[SUDO_BOB])
    luks_locked_again(t, dev, None)


@test("luks")
def menus_offer_recover(t):
    dev = luks_disk(t)
    nbd = stuck_nbd(t, dev)
    t.a("kill -KILL $(cat $XDG_RUNTIME_DIR/remotedisk/*/pid)")
    t.until(lambda: "Nothing is mounted" in t.state(), 30, "the mount to end")
    s = Screen(t)
    s.see("1 broken disk left behind")
    s.keys("Down", "Enter")
    s.see("left behind when their connection")
    s.see("/dev/mapper/mine on /mnt")
    s.keys("Enter")
    s.see("THIS computer")
    s.keys("alice-pw", "Enter")
    s.see("free again")
    s.keys("Enter")
    s.see("Nothing is mounted")
    assert "broken disk" not in s.show()
    s.keys("Escape")
    s.see("ENDED 0")
    t.a("tmux kill-server")
    recovered(t, nbd, f"{nbd}: free again")
    assert "No sessions" in t.a("remotedisk sessions desk", pty=[SUDO_BOB])
    luks_locked_again(t, dev, None)


@test("luks")
def stuck_disk_without_a_record(t):
    """Left behind by an older remotedisk, which kept no record."""
    dev = luks_disk(t)
    nbd = stuck_nbd(t, dev)
    t.L.sh("rm /run/remotedisk-nbd/*")
    t.a("kill -KILL $(cat $XDG_RUNTIME_DIR/remotedisk/*/pid)")
    t.until(lambda: "Nothing is mounted" in t.state(), 30, "the mount to end")
    assert t.L.sh("dd if=/dev/zero of=/mnt/h bs=4k count=1 oflag=direct status=none", ok=False).rc != 0
    out = t.a("echo n | remotedisk recover", ok=False).out
    assert nbd in out and "looks like one of remotedisk's" in out, out
    out = t.a("remotedisk recover --yes", pty=[SUDO_ALICE])
    recovered(t, nbd, out)
    # Without a record, its session on the desktop is unknown: ended by hand.
    t.a("remotedisk sessions desk --stop all", pty=[SUDO_BOB])
    luks_locked_again(t, dev, None)


# ------------------------------------------------------- no known file system


def loop_disk(t, setup=""):
    """A 64 MB loop device on the desktop; `setup` runs with $d set to it."""
    return t.D.sh(f"modprobe loop; truncate -s 64M /root/raw.img; d=$(losetup -f --show /root/raw.img); {setup}\nudevadm settle; echo $d", timeout=60).split()[-1]


def nbd_of(note):
    return re.search(r"/dev/nbd\d+", note).group(0)


@test("raw")
def unknown_disk_only_exclusively(t):
    dev = loop_disk(t)
    part = t.D.sh("truncate -s 64M /root/parts.img; p=$(losetup -fP --show /root/parts.img); echo 'type=83' | sfdisk -q $p; udevadm settle; echo $p").strip()
    out = t.a("remotedisk list desk")
    row = next(l for l in out.splitlines() if l.startswith(dev + " "))
    assert "unknown" in row, out
    assert f"{part}p1 " in out and f"{part} " not in out, out  # the partition, not the disk
    t.fails(t.a, f"remotedisk mount desk {dev} ~/r", "only be used exclusively")
    out = t.a(f"remotedisk mount --exclusive desk {dev} ~/r", pty=[SUDO_BOB, SUDO_ALICE])
    assert "No file system was recognized" in out, out
    nbd = nbd_of(out)
    # Hers, without sudo, until she unmounts it.
    assert t.a(f"stat -c %U {nbd}; printf hello | dd of={nbd} conv=notrunc status=none; head -c 5 {nbd}") == "alice\nhello"
    assert "exclusive" in t.state()
    t.a("remotedisk unmount ~/r")
    assert t.L.sh(f"stat -c %U {nbd}").strip() == "root"
    assert t.D.sh(f"head -c 5 {dev}") == "hello"
    t.D.sh(f"losetup -d {dev} {part}; rm /root/raw.img /root/parts.img")


@test("raw")
def menus_offer_only_exclusive(t):
    dev = loop_disk(t)
    s = Screen(t)
    s.keys("Enter")
    s.see("Which computer")
    s.keys("Enter")  # desk, from ~/.ssh/config
    s.see(dev)
    s.see("no known file system")
    s.keys("Enter")  # the loop device comes first
    s.see("Exclusive only")
    s.keys("Enter")
    s.see("Where should it appear")
    s.keys("Enter")
    s.see("sudo password on desk")
    s.keys("bob-pw", "Enter")
    s.see("THIS computer")
    s.keys("alice-pw", "Enter")
    s.see("No file system was recognized")
    s.keys("Enter")
    s.see("(exclusive, connected)")
    t.a("tmux kill-server; remotedisk unmount --all")
    t.D.sh(f"losetup -d {dev}; rm /root/raw.img")


@test("raw")
def this_computer_may_know_more(t):
    # The remote user's lsblk relies on udev to know the file system. Without
    # that, it cannot read the device itself and sees nothing.
    dev = loop_disk(t, "mkfs.ext4 -q $d; mount $d /mnt; echo inside > /mnt/f; chown bob:bob /mnt/f; umount /mnt")
    t.D.sh(f"udevadm settle; rm /run/udev/data/b$(lsblk -dno MAJ:MIN {dev} | tr -d ' ')")
    assert "unknown" in next(l for l in t.a("remotedisk list desk").splitlines() if l.startswith(dev + " "))
    out = t.a(f"remotedisk mount --exclusive desk {dev} ~/r", pty=[SUDO_BOB, SUDO_ALICE])
    assert "No file system" not in out, out
    assert t.a("cat ~/r/f; stat -c %U ~/r/f") == "inside\nalice\n"
    t.a("remotedisk unmount ~/r")
    t.D.sh(f"losetup -d {dev}; rm /root/raw.img")


# ------------------------------------------------------------------ interface

class Screen:
    """remotedisk's menus in a tmux on the laptop."""

    def __init__(self, t, cmd="remotedisk"):
        self.t = t
        t.a(f"tmux -f /dev/null new-session -d -x 100 -y 30 -s ui '{cmd}; echo ENDED $?; sleep 100'")

    def show(self):
        return self.t.a("tmux capture-pane -pt ui")

    def see(self, text, secs=8, times=1):
        end = time.time() + secs
        while time.time() < end:
            s = self.show()
            if s.count(text) >= times:
                return s
            time.sleep(0.05)
        raise AssertionError(f"“{text}” did not appear:\n{s}")

    def keys(self, *k):
        self.t.a("tmux send-keys -t ui " + " ".join(shlex.quote(x) for x in k))


@test("ui")
def menus_mount_and_unmount(t):
    s = Screen(t)
    s.see("Nothing is mounted")
    s.keys("Enter")
    s.see("Which computer")
    s.keys("Enter")
    s.see("/dev/vda")
    s.keys("Enter")
    s.see("Exclusive")
    s.keys("Enter")
    s.see("Where should it appear")
    s.keys("Enter")
    s.see("sudo password on desk")
    s.keys("nope", "Enter")
    s.see("try again")
    s.keys("bob-pw", "Enter")
    s.see("The disk is now at")
    s.keys("Enter")
    s.see("desk:/dev/vda (shared, connected)")
    t.a("echo x > ~/remotedisk/desk-DATA/fromui")
    s.keys("Down", "Enter")
    s.see("Latency")
    s.keys("Tab", "Tab", "Enter")
    s.see("Keep mounted across boots")
    s.keys("Enter")  # Unmount
    s.see("Nothing is mounted")
    s.keys("Escape")
    s.see("ENDED 0")
    t.a("tmux kill-server")


@test("ui")
def menus_exclusive_with_password_login(t):
    t.a("mv ~/.ssh/id_ed25519 ~/.ssh/known_hosts /tmp/; rm -rf ~/.config/remotedisk")
    s = Screen(t)
    s.see("Nothing is mounted")
    s.keys("Enter")
    s.see("Which computer")
    s.keys("Down", "Enter")
    s.see("Address of the computer")
    s.keys("bob@desktop", "Enter")
    s.see("Which key")
    s.keys("Enter")
    s.see("short name")
    s.keys("Enter")
    s.see("continue connecting")
    s.keys("yes", "Enter")
    s.see("bob@desktop's password")
    s.keys("bob-pw", "Enter")
    s.see("/dev/vdb")
    s.keys("Down", "Enter")
    s.see("Exclusive")
    s.keys("Down", "Space", "Enter")
    s.see("Unmount it there now?")
    s.keys("Enter")
    s.see("Where should it appear")
    s.keys("Enter")
    s.see("sudo password on bob@desktop")
    s.keys("bob-pw", "Enter")
    s.see("THIS computer")
    s.keys("alice-pw", "Enter")
    s.see("The disk is now at")
    s.keys("Enter")
    s.see("(exclusive, connected)")
    t.a("echo x > ~/remotedisk/desktop-MEDIA/fromui")
    # The connection dies; a password login needs the user again.
    t.D.sh("pkill -f '[s]shd(-session)?: bob'")
    t.until(lambda: "needs login" in t.state(), 30, "the login to be needed")
    s.keys("Down", "Enter")
    s.see("Log in")
    s.keys("Enter")
    s.see("bob@desktop's password", times=2)
    s.keys("bob-pw", "Enter")
    s.see("Latency")
    s.keys("Tab", "Tab", "Enter")
    s.see("Keep mounted across boots")
    s.keys("Enter")  # Unmount
    s.see("Nothing is mounted")
    s.keys("Escape")
    s.see("ENDED 0")
    assert t.D.sh("cat /srv/media/fromui") == "x\n"
    t.a("tmux kill-server; mv /tmp/id_ed25519 /tmp/known_hosts ~/.ssh/")


def seconds(t, cmd):
    t0, t1 = t.a(f"date +%s.%N; {{ {cmd}; }} >/dev/null || exit 1; date +%s.%N", timeout=100).split()
    return float(t1) - float(t0)


# ------------------------------------------------------ installer and services

KEY = "~/.ssh/remotedisk_ed25519"


def installed(t):
    """Install both sides the way the README says, once per pair of VMs."""
    if getattr(t.lab, "installed", False):
        return
    t.lab.installed = True
    t.L.sh("loginctl enable-linger alice")  # as if she were logged in
    t.until(lambda: t.a("systemctl --user is-active default.target", ok=False).rc == 0, 10, "alice's session")
    out = t.a("cd ~/src; ./install.sh client --server desktop", pty=[("password for alice", "alice-pw\n")])
    assert "Created the key" in out and "Saved as “desktop”" in out, out
    out = t.a(f"cd ~/src; ./install.sh server --key {KEY}.pub --on desk", pty=[("password for bob", "bob-pw\n")])
    assert "as user bob" in out and "Note" not in out, out


@test("service")
def install_connect_list_mount(t):
    installed(t)
    t.D.sh("systemctl is-enabled remotedisk-server; systemctl is-active remotedisk-server")
    t.a("systemctl --user is-enabled remotedisk; systemctl --user is-active remotedisk")
    out = t.a("remotedisk list remotedisk@desktop")  # uses the saved key
    assert all(x in out for x in ("DATA", "MEDIA", "STICK")), out
    # Any disk, mounted or not, without a password for the server.
    t.D.sh("mount /dev/vda /mnt; echo secret > /mnt/root; chmod 600 /mnt/root; umount /mnt; echo b > /srv/media/bobs; chown bob:bob /srv/media/bobs; chmod 600 /srv/media/bobs")
    for d in ("DATA", "MEDIA", "STICK"):
        t.a(f"remotedisk mount remotedisk@desktop {d} ~/{d}; echo x > ~/{d}/by-alice")
    assert t.a("cat ~/MEDIA/bobs; stat -c %u ~/MEDIA/bobs ~/DATA/by-alice ~/STICK/by-alice").split() == ["b", "1000", "1000", "1000"]
    t.fails(t.a, "cat ~/DATA/root", "Permission denied")
    t.a("remotedisk mount remotedisk@desktop /etc ~/etc")
    t.fails(t.a, "cat ~/etc/shadow", "Permission denied")  # bob's rights, not root's
    t.a("remotedisk unmount --all")
    assert t.D.sh("stat -c %U /srv/media/by-alice").strip() == "bob"
    # Exclusive: only the laptop's own sudo password.
    t.a("remotedisk mount --exclusive --unmount-remote remotedisk@desktop MEDIA ~/e", pty=[SUDO_ALICE])
    assert "media" not in t.D.sh("cat /proc/mounts")
    t.a("cat ~/e/bobs && remotedisk unmount ~/e")
    assert "noatime" in t.D.sh("grep media /proc/mounts")


@test("service")
def encrypted_disk_through_the_service(t):
    installed(t)
    dev = luks_disk(t)
    t.a(f"remotedisk mount remotedisk@desktop {dev} ~/s", pty=[("passphrase of", LUKS_PW + "\n")])  # no sudo at all
    assert t.a("cat ~/s/f; stat -c %u ~/s/f") == "hidden\n1000\n"
    t.a("echo new > ~/s/g; remotedisk unmount ~/s")
    luks_locked_again(t, dev, "new\n")


@test("service")
def the_key_opens_nothing_else(t):
    installed(t)
    ssh = f"ssh -o BatchMode=yes -o IdentitiesOnly=yes -i {KEY}"
    t.fails(t.a, f"{ssh} remotedisk@desktop id", "only be used with remotedisk")
    t.fails(t.a, f"{ssh} remotedisk@desktop", "only be used with remotedisk")
    t.fails(t.a, f"{ssh} remotedisk@desktop 'remotedisk start --kind device --dev /etc/shadow --id {'a' * 32} --local 0:0 --cache 1 --grace 1 --ro 0'", "no disk")
    t.fails(t.a, f"{ssh} remotedisk@desktop 'remotedisk start --kind block --dev /dev/vdd --id {'a' * 32} --local 0:0 --cache 1 --grace 1 --ro 0'", "no disk")
    t.fails(t.a, f"timeout 5 {ssh} -W localhost:22 remotedisk@desktop </dev/null", "")
    t.fails(t.a, f"{ssh} bob@desktop id", "Permission denied")
    t.fails(t.a, "ssh -o BatchMode=yes remotedisk@desktop hello", "Permission denied")  # her normal key
    # Programs of ordinary users on the server cannot use the service either.
    t.fails(t.b, "SSH_ORIGINAL_COMMAND='remotedisk list' /usr/local/lib/remotedisk/helper-* gateway", "not available")
    # A second key can be allowed; nonsense cannot.
    t.a("ssh-keygen -q -t ed25519 -N '' -f ~/key2")
    k = t.a("cat ~/key2.pub").strip()
    sudo = [("password for bob", "bob-pw\n")]
    t.b(f"cd ~/src; ./install.sh server --key '{k}'", pty=sudo)
    t.fails(t.b, "cd ~/src; ./install.sh server --key 'command=\"sh\" ssh-ed25519 AAAA'", "neither a file nor a public key")
    assert "DATA" in t.a("remotedisk list -i ~/key2 remotedisk@desktop") and "DATA" in t.a("remotedisk list remotedisk@desktop")
    assert t.D.sh("grep -c gateway /var/lib/remotedisk/.ssh/authorized_keys").strip() == "2"


@test("service2")
def saved_disks_come_back_by_themselves(t):
    installed(t)
    mounted = lambda: t.a("grep -c fuse.remotedisk /proc/mounts; true").strip() == "1"
    t.a("remotedisk mount --save remotedisk@desktop DATA ~/d; echo 1 > ~/d/f; exec 5> ~/d/held; sleep 60 >&5 2>&1 </dev/null & sleep 1")
    assert "UUID=" in t.a("remotedisk saved")
    # Restarting either service does not disturb what is mounted.
    pid = t.a("cat $XDG_RUNTIME_DIR/remotedisk/*/pid")
    t.D.sh("systemctl restart remotedisk-server; systemctl kill -s KILL --kill-whom=main remotedisk-server")
    t.a("systemctl --user restart remotedisk; echo 2 >> ~/d/f; cat ~/d/f")
    t.D.sh("pkill -f '[s]shd(-session)?: remotedisk'")
    t.a("sleep 1; echo 3 >> ~/d/f")
    assert t.a("cat ~/d/f; cat $XDG_RUNTIME_DIR/remotedisk/*/pid") == "1\n2\n3\n" + pid
    t.L.sh("pkill sleep; true")
    # The server restarts: sessions are gone, and the disk is mounted again.
    t.D.sh("systemctl stop remotedisk-server; pkill -9 -f '[h]elper-.* start'; pkill -f '[s]shd(-session)?: remotedisk'; sleep 1; systemctl start remotedisk-server")
    t.until(lambda: t.a("cat ~/d/f", ok=False).out == "1\n2\n3\n" and t.a("cat $XDG_RUNTIME_DIR/remotedisk/*/pid") != pid, 30, "the disk to come back")
    # Unmounted on purpose: stays away until the next login.
    t.a("remotedisk unmount ~/d; sleep 5")
    assert not mounted()
    t.net(False)
    t.a("systemctl --user restart remotedisk; sleep 1")
    t.net(True)
    t.until(mounted, 25, "the saved disk to be mounted")
    t.a("remotedisk forget ~/d; remotedisk unmount ~/d; systemctl --user restart remotedisk; sleep 3")
    assert not mounted() and "Nothing" in t.a("remotedisk saved")
    out = t.a("remotedisk mount --save --exclusive remotedisk@desktop DATA", ok=False).out
    assert "cannot be mounted automatically" in out, out


@test("service2")
def several_saved_servers(t):
    installed(t)
    out = t.a("remotedisk servers")
    assert "desktop" in out and "remotedisk_ed25519" in out, out
    assert "“bob@desktop”" in t.a("remotedisk add bob@desktop")  # “desktop” is taken
    t.fails(t.a, "remotedisk add --name desktop bob@desktop", "already used")
    t.a("remotedisk add --name bobs bob@desktop")
    out = t.a("remotedisk servers")
    assert out.split()[:2] == ["bobs", "bob@desktop"] and "remotedisk@desktop" in out and len(out.splitlines()) == 2, out
    # A name brings its address and key: the key account only answers to that key.
    assert "DATA" in t.a("remotedisk list desktop") and "DATA" in t.a("remotedisk list bobs")
    t.a("remotedisk mount desktop STICK ~/s; remotedisk mount bobs MEDIA ~/m")
    out = t.a("remotedisk status")
    assert "remotedisk@desktop" in out and "bob@desktop" in out, out
    t.a("remotedisk unmount --all")
    s = Screen(t)
    s.keys("Enter")
    for x in ("bobs", "remotedisk@desktop", "desk ", "from ~/.ssh/config", "New...", "Remove..."):
        s.see(x)
    s.keys("Down", "Down", "Down", "Down", "Enter")
    s.see("should be forgotten")
    s.keys("Enter")
    s.see("Which computer")
    assert "bobs" not in s.show()
    s.keys("Escape")
    s.see("Nothing is mounted")
    s.keys("Escape")
    s.see("ENDED 0")
    t.a("tmux kill-server")
    t.fails(t.a, "remotedisk remove bobs", "No saved computer")
    assert "bob" not in t.a("remotedisk servers")


@test("service2")
def desktop_entry_opens_the_menus(t):
    installed(t)
    d = "/usr/local/share/applications/remotedisk.desktop"
    t.L.sh(f"desktop-file-validate {d}")
    run = t.a(f"sed -n 's/^Exec=//p' {d}").strip()
    # A terminal that runs its command in tmux, where the test can see it.
    t.a("printf '#!/bin/sh\\n[ \"$1\" = -e ] && shift\\nexec \"$@\"\\n' > ~/term; chmod +x ~/term")
    s = Screen(t, f"env PATH=/usr/bin TERMINAL=$HOME/term {run}")  # finds remotedisk outside the PATH
    s.see("Nothing is mounted")
    s.keys("Escape")
    s.see("ENDED 0")
    t.a("tmux kill-server")
    s = Screen(t, f"env TERMINAL=$HOME/term {run} --bogus")
    s.see("Press Enter to close")  # errors stay readable
    s.keys("Enter")
    s.see("ENDED 0")
    t.a("tmux kill-server")


@test("service2")
def keep_mounted_across_boots_from_the_menu(t):
    installed(t)
    mounted = lambda: t.a("grep -c fuse.remotedisk /proc/mounts; true").strip() == "1"
    s = Screen(t)
    s.see("Nothing is mounted")
    s.keys("Enter")
    s.see("Which computer")
    s.keys("Enter")  # desktop, saved by the installer
    s.see("/dev/vda")
    s.keys("Enter")
    s.see("Exclusive")
    s.keys("Enter")  # shared
    s.see("Where should it appear")
    s.keys("Enter")
    s.see("Keep mounted across boots")
    s.keys("Enter")  # only now
    s.see("(shared, connected)")
    assert "Nothing" in t.a("remotedisk saved")
    # Later, from its options.
    s.keys("Down", "Enter")
    s.see("Latency")
    s.keys("Tab", "Tab", "Enter")
    s.see("Off: select to mount it again")
    s.keys("Down", "Enter")
    s.see("Latency")
    s.keys("Tab", "Tab", "Enter")
    s.see("On: mounted again whenever you log in")
    s.keys("Escape")
    s.see("Latency")
    s.keys("Escape")
    s.see("(shared, connected) · kept")
    s.keys("Escape")
    s.see("ENDED 0")
    t.a("tmux kill-server")
    assert "UUID=" in t.a("remotedisk saved")
    # Next boot: nothing mounted, and the service, which the installer turns
    # on, mounts it at login.
    t.a("remotedisk unmount --all; systemctl --user disable -q --now remotedisk")
    assert not mounted()
    out = t.a("cd ~/src; ./install.sh client --update", pty=[("password for alice", "alice-pw\n")])
    assert "Started the client service" in out, out
    t.until(mounted, 25, "the kept disk to be mounted")
    t.a("remotedisk forget ~/remotedisk/desktop-DATA; remotedisk unmount --all")
    # Exclusive mounts cannot be kept: the menu says why.
    t.a("remotedisk mount --exclusive remotedisk@desktop DATA ~/x", pty=[SUDO_ALICE])
    t.fails(t.a, "remotedisk keep ~/x", "sudo password here")
    t.a("remotedisk unmount ~/x")


@test("service2")
def menus_connect_list_select(t):
    installed(t)
    t.a("mv ~/.config/remotedisk/hosts ~/.config/remotedisk/old; mv ~/.ssh/config ~/.ssh/config.old")
    s = Screen(t)
    s.see("Nothing is mounted")
    s.keys("Enter")
    s.see("Address of the computer")
    s.keys("remotedisk@desktop", "Enter")
    s.see("Which key")
    s.keys("Down", "Enter")  # default, remotedisk_ed25519, other
    s.see("short name")
    s.keys("Enter")
    s.see("/dev/vda")
    s.keys("Enter")
    s.see("Exclusive")
    s.keys("Enter")
    s.see("Where should it appear")
    s.keys("Enter")
    s.see("Only now")
    s.keys("Down", "Enter")
    s.see("(shared, connected)")
    assert "UUID=" in t.a("remotedisk saved") and "remotedisk_ed25519" in t.a("cat ~/.config/remotedisk/hosts")
    s.keys("Down", "Enter")
    s.see("Latency")
    s.keys("Tab", "Tab", "Enter")
    s.see("Keep mounted across boots")
    s.keys("Enter")  # Unmount
    s.see("Stop doing that")
    s.keys("Enter")
    s.see("Nothing is mounted")
    s.keys("Escape")
    s.see("ENDED 0")
    assert "Nothing" in t.a("tmux kill-server; mv ~/.ssh/config.old ~/.ssh/config; remotedisk saved")


@test("service2")
def update_keeps_disks_mounted(t):
    installed(t)
    t.a("remotedisk mount remotedisk@desktop DATA ~/d; echo 1 > ~/d/f; remotedisk keep ~/d")
    pid = t.a("cat $XDG_RUNTIME_DIR/remotedisk/*/pid")
    cpid = t.a("systemctl --user show -p MainPID --value remotedisk")
    spid = t.D.sh("systemctl show -p MainPID --value remotedisk-server")
    # This checkout follows another one, which has a new commit that even
    # changes update.sh itself.
    g = "git -c user.name=t -c user.email=t@t"
    t.a(f"""cd ~/src && git init -q && git add -A && {g} commit -qm one && git clone -q --bare . ~/up.git
git remote add origin ~/up.git && git fetch -q origin && git branch -q -u origin/$(git branch --show-current)
git clone -q ~/up.git ~/other && cd ~/other && echo '# changed' >> update.sh && {g} commit -qam 'a new version' && git push -q""")
    # The VMs cannot build: the build directory is read-only here.
    t.a("mkdir -p ~/bin; printf '#!/bin/sh\\necho building\\n' > ~/bin/make; chmod +x ~/bin/make")
    sudo = [("password for alice", "alice-pw\n"), ("password for bob", "bob-pw\n")]
    t.fails(t.a, "cd ~/src && ./install.sh server --update --on remotedisk@desktop", "your own account")
    # A login shell that is not sh, such as fish, gets every command through sh.
    t.D.sh("""printf '#!/bin/sh\\ncase "$2" in "exec sh -c "*) exec /bin/sh -c "$2" ;; esac\\necho "not sh: $2" >&2; exit 1\\n' > /etc/notsh
chmod 755 /etc/notsh; echo /etc/notsh >> /etc/shells; usermod -s /etc/notsh bob""")
    try:
        out = t.a("cd ~/src && PATH=~/bin:$PATH ./update.sh --on desk", pty=sudo, timeout=90)
    finally:
        t.D.sh("usermod -s /bin/bash bob; sed -i /notsh/d /etc/shells")
    assert "new: " in out and "a new version" in out and "building" in out, out
    assert "remotedisk is up to date" in out and "server on desktop is up to date" in out, out
    assert "Kept mounted across boots:" in out and "/home/alice/d" in out and "not running" not in out, out
    assert t.a("tail -n 1 ~/src/update.sh") == "# changed\n"
    # Services restarted, the mounted disk never noticed.
    assert t.a("systemctl --user show -p MainPID --value remotedisk") != cpid
    assert t.D.sh("systemctl show -p MainPID --value remotedisk-server") != spid
    assert t.a("echo 2 >> ~/d/f; cat ~/d/f; cat $XDG_RUNTIME_DIR/remotedisk/*/pid") == "1\n2\n" + pid
    assert "connected" in t.state()
    assert "Already the newest version" in t.a("cd ~/src && PATH=~/bin:$PATH ./update.sh", pty=sudo)
    t.a("rm -rf ~/up.git ~/other ~/bin ~/src/.git; remotedisk forget ~/d; remotedisk unmount ~/d")


@test("service2")
def warns_about_another_server_version(t):
    installed(t)
    # The installed program, not the one in the build directory.
    rd = "/usr/local/bin/remotedisk list remotedisk@desktop"
    assert "Note" not in t.a(rd)
    # This computer was updated, the server not.
    h = "/usr/local/lib/remotedisk/helper-$(uname -m)"
    t.L.sh(f"cp {h} /root/h; printf x >> {h}")
    try:
        out = t.a(rd)
    finally:
        t.L.sh(f"mv /root/h {h}")
    assert "different version" in out and "update.sh --on you@desktop" in out, out


@test("service2")
def uninstall_leaves_nothing(t):
    installed(t)
    a, b = [("password for alice", "alice-pw\n")], [("password for bob", "bob-pw\n")]
    t.a("remotedisk mount remotedisk@desktop DATA ~/d")
    t.fails(t.b, "cd ~/src; ./install.sh server --uninstall", "still in use", pty=b)
    t.a("cd ~/src; ./install.sh client --uninstall", pty=a)
    t.b("cd ~/src; ./install.sh server --uninstall", pty=b)
    for m in (t.L, t.D):
        left = m.sh("find /etc /usr/local /var/lib /run -iname '*remotedisk*' -not -path '/run/user/*' -not -path '/run/udev/*'; grep remotedisk /etc/passwd /etc/group /etc/shadow; true")
        assert not left, left
    t.lab.installed = False


def speed_run(t, title, ms, mbit, exclusive):
    """Not pass/fail except for generous limits; prints what it measures."""
    mb = 60 if mbit else 200
    t.D.sh("rm -rf /srv/media/*")
    t.b(f"""head -c {mb}M /dev/urandom > /srv/media/big; mkdir /srv/media/tree; cd /srv/media/tree
        for d in $(seq 10); do mkdir $d; for f in $(seq 50); do echo $d-$f > $d/$f; done; done; sync""")
    t.D.sh("echo 3 > /proc/sys/vm/drop_caches")
    t.delay(ms, mbit)
    t.mount(("--exclusive --unmount-remote " if exclusive else "") + "desk MEDIA ~/m")
    print(f"  {title}:", end="", flush=True)
    r = {}
    for k, cmd, f in (
        ("read MB/s", "dd if=$HOME/m/big bs=1M status=none", lambda s: mb / s),
        ("write MB/s", f"dd if=/dev/zero of=$HOME/m/w bs=1M count={min(mb, 150)} conv=fsync status=none", lambda s: min(mb, 150) / s),
        ("ls -lR of 500 files, s", "ls -lR ~/m/tree", lambda s: s),
        ("reading 100 of them, s", "cat ~/m/tree/[12]/*", lambda s: s),
        ("creating 50, s", "mkdir ~/m/n; for i in $(seq 50); do echo $i > ~/m/n/$i; done; sync", lambda s: s),
        ("one lookup, ms", "test -e ~/m/no1 -o -e ~/m/no2 -o -e ~/m/no3 -o -e ~/m/no4 || true", lambda s: 250 * s),
    ):
        r[k] = f(seconds(t, cmd))
        print(f"  {k}: {r[k]:.2f}" if r[k] < 10 else f"  {k}: {r[k]:.0f}", end="", flush=True)
    print(flush=True)
    t.delay()
    t.a("remotedisk unmount ~/m")
    return r


@test("speed")
def speed_fast_network(t):
    ssh = seconds(t, "ssh -o Ciphers=aes128-gcm@openssh.com desk 'head -c 400M /dev/zero'")
    print(f"  plain ssh: {400 / ssh:.0f} MB/s", flush=True)
    for x in (False, True):
        r = speed_run(t, f"{'exclusive' if x else 'shared'}, direct", 0, 0, x)
        assert min(r["read MB/s"], r["write MB/s"]) > 400 / ssh / 5, r


@test("speed")
def speed_slow_network(t):
    for x in (False, True):
        r = speed_run(t, f"{'exclusive' if x else 'shared'}, 20 ms, 200 Mbit/s", 20, 200, x)
        assert min(r["read MB/s"], r["write MB/s"]) > 12, r


# --------------------------------------------------------------------- runner

out_lock = threading.Lock()


def run_group(name, tests, keep, stop=False):
    tmp = tempfile.mkdtemp(prefix=f"remotedisk-{name}-")
    res, lab = [], None
    try:
        try:
            lab = vm.Lab(tmp, name.startswith("service"))
        except Exception:
            traceback.print_exc()
            return [(f.__name__, False) for f in tests]
        for f in tests:
            t, start = T(lab), time.time()
            try:
                f(t)
                t.clean()
                err = None
            except Exception as e:
                err = f"{e}" if isinstance(e, AssertionError) and str(e) else traceback.format_exc()
                err += f"\n(line {traceback.extract_tb(e.__traceback__)[1 if len(traceback.extract_tb(e.__traceback__)) > 1 else 0].lineno} of run.py)"
                try:
                    err += "\nlogs: " + lab.laptop.sh("cd /run/user/1000/remotedisk && tail -qn 5 */*.log; dmesg | tail -n 4", ok=False, timeout=5).out
                except Exception:
                    pass
            with out_lock:
                print(f"{'FAIL' if err else 'ok  '} {name}/{f.__name__} ({time.time() - start:.1f}s)" + (f"\n{err}\n" if err else ""), flush=True)
            res.append((f.__name__, err is None))
            if err and (stop or f is tests[-1]):
                break
            if err:  # do not let one failure spoil the rest
                lab.close()
                shutil.rmtree(tmp)
                os.mkdir(tmp)
                lab = vm.Lab(tmp, name.startswith("service"))
        return res
    finally:
        if lab:
            lab.close()
        if keep:
            print("logs of", name, "are in", tmp)
        else:
            shutil.rmtree(tmp, ignore_errors=True)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("-j", type=int, default=max(1, min(3, (os.cpu_count() or 2) // 2)), help="VM pairs at the same time (2.3 GB of memory each; never more than fits)")
    p.add_argument("-k", action="store_true")
    p.add_argument("-x", action="store_true", help="stop a group at its first failure")
    p.add_argument("names", nargs="*")
    a = p.parse_args()
    for f in ("remotedisk", f"helper-{os.uname().machine}"):
        if not os.path.exists(f"{vm.ROOT}/build/{f}"):
            sys.exit("Run make first.")
    pick = {g: [f for f in fs if not a.names or g in a.names or f.__name__ in a.names] for g, fs in GROUPS.items()}
    pick = {g: fs for g, fs in pick.items() if fs}
    if not pick:
        sys.exit("Groups and tests:\n" + "\n".join(f"  {g}: {', '.join(f.__name__ for f in fs)}" for g, fs in GROUPS.items()))
    start = time.time()
    speed = pick.pop("speed", None)
    with ThreadPoolExecutor(a.j) as ex:
        res = [r for rs in ex.map(lambda g: run_group(g, pick[g], a.k, a.x), pick) for r in rs]
    if speed:  # alone, so that nothing distorts it
        res += run_group("speed", speed, a.k)
    bad = [n for n, ok in res if not ok]
    print(f"\n{len(res) - len(bad)} of {len(res)} passed in {time.time() - start:.0f}s" + (f". Failed: {', '.join(bad)}" if bad else ""))
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
