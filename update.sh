#!/bin/sh
# Brings remotedisk up to date: gets the newest source, builds it, and
# reinstalls it wherever it is installed on this computer. Mounted disks keep
# working. See --help.
set -eu

usage() {
    cat <<'X'
Usage: update.sh [--no-pull] [--on [USER@]HOST]...

  Gets the newest version (git pull, if this checkout follows a remote),
  builds it, and updates what is installed here: the client, the server, or
  both. Keys, settings and saved computers stay as they are.

  --no-pull      build and install the files as they are now
  --on HOST      also update the remotedisk server on HOST, over ssh. Give it
                 once for every server
X
}
die() { echo "update.sh: $*" >&2; exit 1; }

# git pull may replace this very file while sh is still reading it: run
# from a copy.
if [ -z "${RD_UPDATE_DIR:-}" ]; then
    RD_UPDATE_DIR=$(cd "$(dirname "$0")" && pwd)
    export RD_UPDATE_DIR
    copy=$(mktemp)
    cp "$0" "$copy"
    sh "$copy" "$@" && r=0 || r=$?
    rm -f "$copy"
    exit $r
fi
here=$RD_UPDATE_DIR

pull=1 on=''
while [ $# -gt 0 ]; do
    case $1 in
        --no-pull) pull=''; shift ;;
        --on)
            [ $# -ge 2 ] || die "--on needs a host"
            case $2 in -*|*[!A-Za-z0-9@._:-]*) die "“$2” is not a host name" ;; esac
            on="$on $2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; die "unknown option $1" ;;
    esac
done
[ "$(id -u)" != 0 ] || die "run this as yourself, not as root. It uses sudo where needed"

PREFIX=/usr/local
client=''; [ -e "$PREFIX/bin/remotedisk" ] && client=1
server=''; [ -e /etc/systemd/system/remotedisk-server.service ] && server=1
[ -n "$client$server$on" ] || die "remotedisk is not installed here. Use install.sh first"

cd "$here"
if [ -n "$pull" ]; then
    if ! git rev-parse --git-dir >/dev/null 2>&1; then
        echo "Not a git checkout: using the files as they are."
    elif ! git rev-parse --abbrev-ref --symbolic-full-name '@{u}' >/dev/null 2>&1; then
        echo "This checkout follows no remote branch: using the files as they are."
    else
        before=$(git rev-parse HEAD)
        # Only fast-forward: never merge into, or throw away, local changes.
        git pull --ff-only || die "git pull failed; nothing was changed. Fix that, or use --no-pull"
        if [ -n "$(git submodule status 2>/dev/null)" ]; then
            git submodule update --init --recursive || die "updating libgoodtui failed; nothing was installed"
        fi
        if [ "$before" = "$(git rev-parse HEAD)" ]; then
            echo "Already the newest version."
        else
            git --no-pager log --oneline "$before..HEAD" | sed 's/^/  new: /'
        fi
    fi
fi

make -C "$here" || die "the build failed; nothing was installed"

# The installer is the new one now, too.
[ -z "$client" ] || sh "$here/install.sh" client --update
[ -z "$server" ] || sh "$here/install.sh" server --update
# Disks kept across boots, and whether the service that mounts them runs.
if [ -n "$client" ] && [ -s "${XDG_CONFIG_HOME:-$HOME/.config}/remotedisk/mounts" ]; then
    echo "Kept mounted across boots:"
    "$PREFIX/bin/remotedisk" saved | sed 's/^/  /'
    if command -v systemctl >/dev/null && ! systemctl --user is-active -q remotedisk.service 2>/dev/null; then
        echo "update.sh: the client service is not running, so they are not mounted at login. See: systemctl --user status remotedisk" >&2
    fi
fi
for h in $on; do
    echo "Updating the server on $h..."
    sh "$here/install.sh" server --update --on "$h"
done
