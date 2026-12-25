#!/bin/sh
# Installs remotedisk with its systemd services. See --help.
set -eu

PREFIX=/usr/local
LIB=$PREFIX/lib/remotedisk
ACCOUNT=remotedisk
STATE=/var/lib/remotedisk
CONF=/etc/remotedisk/server.conf
SUNIT=/etc/systemd/system/remotedisk-server.service
CUNIT=/etc/systemd/user/remotedisk.service

usage() {
    cat <<'X'
Usage:
  install.sh client [--server HOST]... [--key FILE]
      Install on the computer that uses the disks. Run it as yourself.
      --server HOST  save HOST (as remotedisk@HOST) with the key. Give it once
                     for every server; add more later with: remotedisk add
      --key FILE     private ssh key for that server; created if missing
                     (default: ~/.ssh/remotedisk_ed25519)

  install.sh server --key KEY [--user USER] [--on [USER@]HOST]
      Install on the computer that has the disks.
      --key KEY      public ssh key that may connect: a file or the key itself.
                     Run again with another key to allow that one, too
      --user USER    whose permissions clients get (default: you)
      --on HOST      do it on HOST, over ssh, instead of on this computer

  install.sh client|server --update [--on HOST]
      Replace the programs with the ones built here, keeping keys, settings
      and saved computers. Mounted disks keep working. See also: update.sh

  install.sh client|server --uninstall
X
}
die() { echo "install.sh: $*" >&2; exit 1; }
note() { echo "Note: $*" >&2; }
root() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }
have() { command -v "$1" >/dev/null 2>&1; }

here=$(cd "$(dirname "$0")" && pwd)
arch=$(uname -m)
role=${1:-}
[ $# -gt 0 ] && shift
server='' key='' user='' on='' uninstall='' update=''
while [ $# -gt 0 ]; do
    case $1 in
        --server|--key|--user|--on)
            [ $# -ge 2 ] || die "$1 needs a value"
            case $1 in --server)
                case $2 in -*|*[!A-Za-z0-9@._:-]*) die "“$2” is not a host name" ;; esac
                server="$server $2" ;; --key) key=$2 ;; --user) user=$2 ;; --on) on=$2 ;; esac
            shift 2 ;;
        --uninstall) uninstall=1; shift ;;
        --update) update=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; die "unknown option $1" ;;
    esac
done
case $on in -*) die "that is not a host name" ;; esac

# Fill in a unit file and install it.
unit() {
    t=$(mktemp)
    sed "s|@PREFIX@|$PREFIX|g; s|@ARCH@|$arch|g" "$here/contrib/$1" > "$t"
    root install -Dm644 "$t" "$2"
    rm -f "$t"
}

# Sets $pub to one checked public key.
read_key() {
    [ -n "$key" ] || die "say which ssh key may connect: --key FILE.pub"
    if [ -f "$key" ]; then
        f=$key
        # Someone gave us the private key: use the public half, never send it.
        if ! grep -qE '^(ssh-|ecdsa-|sk-)' "$f"; then f=$key.pub; fi
        [ -f "$f" ] || die "$key is not a public key, and there is no $key.pub"
        pub=$(grep -E '^(ssh-|ecdsa-|sk-)' "$f" | head -n 1)
    else
        pub=$key
    fi
    pub=$(printf '%s\n' "$pub" | head -n 1 | tr -d '\r')
    case $pub in ssh-*|ecdsa-*|sk-*) ;; *) die "“$key” is neither a file nor a public key" ;; esac
    t=$(mktemp)
    printf '%s\n' "$pub" > "$t"
    if ! ssh-keygen -lf "$t" >/dev/null 2>&1; then rm -f "$t"; die "“$pub” is not a valid public key"; fi
    rm -f "$t"
}

server_on() {
    case $on in
        "$ACCOUNT"@*) die "log in to $on with your own account, which has sudo, not as $ACCOUNT: --on you@${on#*@}" ;;
    esac
    [ -n "$update" ] || read_key
    d=$(mktemp -d)
    trap 'ssh -o ControlPath="$d/cm" -O exit -- "$on" 2>/dev/null; rm -rf "$d"' EXIT
    mkdir -p "$d/files/build"
    cp -r "$here/install.sh" "$here/contrib" "$here/README.md" "$d/files/"
    cp "$here"/build/helper-* "$d/files/build/" 2>/dev/null || die "run make first"
    [ -n "$update" ] || printf '%s\n' "$pub" > "$d/files/key.pub"
    # One login for both steps: a password is asked once. Each remote command
    # runs in sh, whatever the login shell there is.
    cm="-o ControlMaster=auto -o ControlPath=$d/cm -o ControlPersist=120"
    # shellcheck disable=SC2086
    r=$(tar -C "$d/files" -czf - . | ssh $cm -- "$on" "exec sh -c 'd=\$(mktemp -d) && tar -C \"\$d\" -xzf - && echo RD-DIR \$d'" | sed -n 's/^RD-DIR //p')
    case $r in /*) ;; *) die "could not copy the files to $on" ;; esac
    u=''
    if [ -n "$user" ]; then
        case $user in *[!A-Za-z0-9._-]*) die "bad user name" ;; esac
        u="--user $user"
    fi
    what="--key $r/key.pub $u"
    [ -z "$update" ] || what=--update
    tty=''; [ -t 0 ] && tty=-t
    # shellcheck disable=SC2086
    ssh $cm $tty -- "$on" "exec sh -c 'sh $r/install.sh server $what; r=\$?; rm -rf $r; exit \$r'"
}

check_sshd() {
    s=$(command -v sshd || echo /usr/sbin/sshd)
    c=$(root "$s" -T -C "user=$ACCOUNT,host=localhost,addr=127.0.0.1" 2>/dev/null) || { note "could not check the configuration of sshd"; return 0; }
    printf '%s\n' "$c" | grep -qi '^pubkeyauthentication yes' || note "sshd does not accept keys (PubkeyAuthentication)"
    printf '%s\n' "$c" | grep -i '^authorizedkeysfile' | grep -qi '\.ssh/authorized_keys' || note "sshd does not read ~/.ssh/authorized_keys (AuthorizedKeysFile), so the key will not work"
    if printf '%s\n' "$c" | grep -qiE '^allow(users|groups) ' && ! printf '%s\n' "$c" | grep -qiE "^allow(users|groups) .*$ACCOUNT"; then
        note "sshd only lets certain users in. Add $ACCOUNT to AllowUsers or AllowGroups"
    fi
    systemctl is-active -q sshd ssh sshd.socket ssh.socket 2>/dev/null || note "sshd does not seem to run. Enable it, or nobody can connect"
}

start_server() {
    root systemctl daemon-reload
    root systemctl enable -q remotedisk-server.service
    # Sessions are separate processes and keep running (KillMode=process).
    root systemctl restart remotedisk-server.service
    i=0
    while [ ! -S /run/remotedisk/server.sock ]; do
        i=$((i + 1))
        [ $i -lt 50 ] || { root journalctl -n 5 --no-pager -u remotedisk-server.service >&2; die "the service did not start"; }
        sleep 0.1
    done
}

update_server() {
    [ -f "$CONF" ] && [ -e "$SUNIT" ] || die "the server is not installed here. Use: install.sh server --key KEY"
    [ -f "$here/build/helper-$arch" ] || die "build/helper-$arch is missing. Run make (or: make helper TARGET=$arch-unknown-linux-gnu)"
    root install -Dm755 "$here/build/helper-$arch" "$LIB/helper-$arch"
    root install -Dm644 "$here/README.md" "$PREFIX/share/doc/remotedisk/README.md"
    unit remotedisk-server.service "$SUNIT"
    start_server
    echo "The remotedisk server on $(uname -n) is up to date."
}

install_server() {
    have systemctl || die "this needs systemd"
    [ -f "$here/build/helper-$arch" ] || die "build/helper-$arch is missing. Run make (or: make helper TARGET=$arch-unknown-linux-gnu)"
    for c in lsblk mount useradd ssh-keygen; do have "$c" || PATH=$PATH:/usr/sbin:/sbin have "$c" || die "$c is missing"; done
    read_key
    # Keep the configured user when only adding a key.
    [ -n "$user" ] || user=$(sed -n 's/^user=//p' "$CONF" 2>/dev/null || true)
    [ -n "$user" ] || user=${SUDO_USER:-$(id -un)}
    [ "$(id -u "$user" 2>/dev/null || echo 0)" != 0 ] || die "“$user” is not an ordinary user. Use --user"

    root install -Dm755 "$here/build/helper-$arch" "$LIB/helper-$arch"
    root install -Dm644 "$here/README.md" "$PREFIX/share/doc/remotedisk/README.md"
    if ! id "$ACCOUNT" >/dev/null 2>&1; then
        root env PATH="$PATH:/usr/sbin:/sbin" useradd --system --user-group --no-create-home --home-dir "$STATE" --shell /bin/sh --comment "remotedisk clients" "$ACCOUNT"
    fi
    # No password can match, but unlike a locked account, keys work.
    root env PATH="$PATH:/usr/sbin:/sbin" usermod -p '*' "$ACCOUNT"

    # Owned by root, so that the account cannot change its own restrictions.
    root install -d -m755 "$STATE" "$STATE/.ssh"
    a=$STATE/.ssh/authorized_keys
    [ -f "$a" ] || root install -m644 /dev/null "$a"
    if ! grep -qF "$(printf '%s\n' "$pub" | cut -d' ' -f2)" "$a"; then
        printf 'restrict,command="%s gateway" %s\n' "$LIB/helper-$arch" "$pub" | root tee -a "$a" >/dev/null
    fi
    if have restorecon; then root restorecon -R "$STATE" "$LIB" || true; fi

    t=$(mktemp)
    printf '# Clients get exactly the file permissions of this user.\nuser=%s\n' "$user" > "$t"
    root install -Dm644 "$t" "$CONF"
    rm -f "$t"
    unit remotedisk-server.service "$SUNIT"
    start_server
    check_sshd
    echo "The remotedisk server runs, now and after every boot."
    echo "Clients with this key can use any disk of this computer, as user $user:"
    echo "  remotedisk connect $ACCOUNT@$(uname -n)"
}

uninstall_server() {
    h=$LIB/helper-$arch
    u=$(sed -n 's/^user=//p' "$CONF" 2>/dev/null || true)
    if [ -x "$h" ] && [ -n "$u" ] && root "$h" sessions --owner "$(id -u "$u"):$(id -g "$u")" | grep .; then
        die "these disks are still in use. Unmount them on the client first"
    fi
    root systemctl disable -q --now remotedisk-server.service 2>/dev/null || true
    root rm -f "$SUNIT" "$CONF" "$STATE/.ssh/authorized_keys"
    root systemctl daemon-reload
    root rmdir "$STATE/.ssh" "$STATE" /etc/remotedisk 2>/dev/null || true
    if id "$ACCOUNT" >/dev/null 2>&1; then
        # Idle connections of clients. Nothing else runs as this account.
        root loginctl terminate-user "$ACCOUNT" 2>/dev/null || true
        root pkill -u "$ACCOUNT" 2>/dev/null || true
        i=0
        while pgrep -u "$ACCOUNT" >/dev/null && [ $i -lt 50 ]; do i=$((i + 1)); sleep 0.1; done
        root env PATH="$PATH:/usr/sbin:/sbin" userdel "$ACCOUNT"
    fi
    # Depending on login.defs, userdel leaves the group.
    if getent group "$ACCOUNT" >/dev/null; then root env PATH="$PATH:/usr/sbin:/sbin" groupdel "$ACCOUNT"; fi
    # A client may be installed on the same computer.
    [ -e "$PREFIX/bin/remotedisk" ] || root rm -rf "$LIB" "$PREFIX/share/doc/remotedisk"
    echo "The remotedisk server is removed."
}

install_client() {
    [ "$(id -u)" != 0 ] || die "run this as yourself, not as root. It uses sudo where needed"
    if [ -n "$update" ]; then
        [ -e "$PREFIX/bin/remotedisk" ] || die "remotedisk is not installed here. Use: install.sh client"
    fi
    if [ ! -x "$here/build/remotedisk" ] || [ ! -f "$here/build/helper-$arch" ]; then make -C "$here"; fi
    root install -Dm755 "$here/build/remotedisk" "$PREFIX/bin/remotedisk"
    for h in "$here"/build/helper-*; do root install -Dm755 "$h" "$LIB/${h##*/}"; done
    root install -Dm644 "$here/README.md" "$PREFIX/share/doc/remotedisk/README.md"
    root install -Dm755 "$here/contrib/remotedisk-open" "$LIB/remotedisk-open"
    unit remotedisk.desktop "$PREFIX/share/applications/remotedisk.desktop"
    if have update-desktop-database; then root update-desktop-database -q "$PREFIX/share/applications" || true; fi
    have fusermount3 || have fusermount || note "shared mode needs the fuse3 package"
    if have systemctl; then
        unit remotedisk.service "$CUNIT"
        if [ -n "$update" ]; then
            # A running service runs the new version. One that is off stays
            # so, unless disks are to be kept across boots: they need it.
            if systemctl --user daemon-reload 2>/dev/null; then
                if systemctl --user is-active -q remotedisk.service; then
                    systemctl --user restart remotedisk.service
                elif [ -s "${XDG_CONFIG_HOME:-$HOME/.config}/remotedisk/mounts" ]; then
                    systemctl --user enable -q --now remotedisk.service && echo "Started the client service, which mounts the disks you keep across boots."
                fi
            fi
        elif systemctl --user daemon-reload 2>/dev/null; then
            systemctl --user enable -q remotedisk.service
            systemctl --user restart remotedisk.service
        else
            root systemctl --global enable -q remotedisk.service
            note "there is no systemd user session here; the service starts at your next login"
        fi
    else
        note "no systemd: saved disks are only mounted while “remotedisk service” runs"
    fi
    if [ -n "$update" ]; then
        echo "remotedisk is up to date. Disks mounted now keep the old version until they are mounted again."
        return 0
    fi
    echo "remotedisk is installed."
    [ -n "$server$key" ] || { echo "Start with: remotedisk"; return 0; }

    [ -n "$key" ] || key=$HOME/.ssh/remotedisk_ed25519
    case $key in *.pub) key=${key%.pub} ;; esac
    if [ ! -f "$key" ]; then
        mkdir -p -m700 "$(dirname "$key")"
        # No passphrase, as nobody can type one at login. The server only
        # accepts this key for remotedisk.
        ssh-keygen -q -t ed25519 -N '' -C "remotedisk $(id -un)@$(uname -n)" -f "$key"
        echo "Created the key $key"
    fi
    [ -n "$server" ] || return 0
    for s in $server; do
        case $s in *@*) host=$s ;; *) host=$ACCOUNT@$s ;; esac
        "$PREFIX/bin/remotedisk" add "$host" -i "$key"
    done
    echo "If a server is not set up yet:"
    echo "  $here/install.sh server --key $key.pub --on you@SERVER"
    echo "Then start “Remote Disks” from the applications menu, or: remotedisk"
}

uninstall_client() {
    [ "$(id -u)" != 0 ] || die "run this as yourself, not as root"
    if have remotedisk; then remotedisk unmount --all || die "unmount everything first"; fi
    systemctl --user disable -q --now remotedisk.service 2>/dev/null || true
    root systemctl --global disable -q remotedisk.service 2>/dev/null || true
    root rm -f "$CUNIT" "$PREFIX/bin/remotedisk" "$PREFIX/share/applications/remotedisk.desktop" "$LIB/remotedisk-open"
    # Records of nbd devices; one still there belongs to a broken device.
    root rmdir /run/remotedisk-nbd 2>/dev/null || true
    if have update-desktop-database; then root update-desktop-database -q "$PREFIX/share/applications" 2>/dev/null || true; fi
    systemctl --user daemon-reload 2>/dev/null || true
    [ -e "$SUNIT" ] || root rm -rf "$LIB" "$PREFIX/share/doc/remotedisk"
    echo "remotedisk is removed. Your settings are still in ~/.config/remotedisk"
}

case $role in
    client) if [ -n "$uninstall" ]; then uninstall_client; else install_client; fi ;;
    server)
        if [ -n "$uninstall" ]; then uninstall_server
        elif [ -n "$on" ]; then server_on
        elif [ -n "$update" ]; then update_server
        else install_server; fi ;;
    -h|--help|'') usage ;;
    *) usage >&2; die "say client or server" ;;
esac
