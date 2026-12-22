"""Runs inside the VMs and executes commands for the test program."""
import base64, glob, json, os, pty, pwd, select, signal, subprocess, threading, time

port = next(p for p in glob.glob("/dev/vport*") if open(f"/sys/class/virtio-ports/{os.path.basename(p)}/name").read().strip() == "agent")
fd = os.open(port, os.O_RDWR)
lock = threading.Lock()


def send(m):
    b = (json.dumps(m) + "\n").encode()
    with lock:
        while b:
            b = b[os.write(fd, b):]


def execute(m):
    u = pwd.getpwnam(m["user"])
    env = {"PATH": "/opt/remotedisk:/usr/bin", "HOME": u.pw_dir, "USER": u.pw_name, "TERM": "xterm-256color", "LANG": "C.UTF-8",
           "XDG_RUNTIME_DIR": f"/run/user/{u.pw_uid}", "SHELL": "/bin/bash"}

    def become():
        os.initgroups(u.pw_name, u.pw_gid)
        os.setgid(u.pw_gid)
        os.setuid(u.pw_uid)
        os.chdir(u.pw_dir)
        os.umask(0o022)

    argv = ["/bin/bash", "-c", m["cmd"]]
    end = time.time() + m["timeout"]
    if not m["pty"]:
        with open(f"/tmp/.out{m['id']}", "w+b") as out:  # a file: background processes may keep it open
            p = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=out, stderr=subprocess.STDOUT, env=env, preexec_fn=become, start_new_session=True)
            try:
                p.communicate(m["stdin"].encode(), timeout=m["timeout"])
                rc = p.returncode
            except subprocess.TimeoutExpired:
                os.killpg(p.pid, signal.SIGKILL)
                rc = 124
            out.seek(0)
            data = out.read()
        os.unlink(f"/tmp/.out{m['id']}")
        return rc, data
    pid, t = pty.fork()
    if pid == 0:
        become()
        os.execve(argv[0], argv, env)
    data, seen, todo, rc = b"", 0, list(m["pty"]), None
    while time.time() < end:
        if select.select([t], [], [], 0.1)[0]:
            try:
                data += os.read(t, 65536)
            except OSError:
                break
        if todo and (i := data.find(todo[0][0].encode(), seen)) >= 0:
            seen = i + len(todo[0][0])
            time.sleep(0.1)
            os.write(t, todo.pop(0)[1].encode())
    else:
        os.kill(pid, signal.SIGKILL)
        rc = 124
    st = os.waitpid(pid, 0)[1]
    return rc or os.waitstatus_to_exitcode(st), data


def handle(m):
    try:
        rc, out = execute(m)
    except Exception as e:
        rc, out = 125, repr(e).encode()
    send({"id": m["id"], "rc": rc, "out": base64.b64encode(out).decode()})


send({"id": 0})
buf = b""
while True:
    b = os.read(fd, 65536)
    if not b:
        time.sleep(0.05)
        continue
    buf += b
    while b"\n" in buf:
        l, buf = buf.split(b"\n", 1)
        threading.Thread(target=handle, args=(json.loads(l),), daemon=True).start()
