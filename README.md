# remotedisk

Use a disk of another Linux computer as if it were plugged into this one. All it needs is ssh: every byte goes through one ssh connection to port 22 (or whatever port or tunnel your ssh setup uses).

```sh
remotedisk                              # menus: connect, pick a disk, done
remotedisk connect me@desktop           # the same, straight to the disks of desktop
remotedisk list me@desktop              # or as commands
remotedisk mount me@desktop DATA        # by label, device, UUID=, or folder
remotedisk status
remotedisk unmount ~/remotedisk/desktop-DATA
```

`remotedisk --help` lists all options. Names from `~/.ssh/config`, keys, agents, passwords, 2FA and jump hosts work, because your own `ssh` makes the connection.

## Saved computers

Save as many computers as you like, each with its own key and a short name:

```sh
remotedisk add remotedisk@desktop -i ~/.ssh/remotedisk_ed25519   # called "desktop"
remotedisk add --name nas admin@192.168.1.5:2222 -i ~/.ssh/nas
remotedisk servers                      # the list
remotedisk connect nas                  # a name brings its address, port and key
remotedisk remove nas
```

The menu lists them under *Connect*, together with the hosts in `~/.ssh/config`. *New...* adds one (address, key, name) and *Remove...* forgets one. A computer you connect to is saved by itself, under the part of its address after the `@`.

## Desktop entry

*Remote Disks* appears in the applications menu after `install.sh client` or `make install`. It opens the menus in your terminal: the one in `$REMOTEDISK_TERMINAL` or `$TERMINAL` if set, otherwise whatever `xdg-terminal-exec` or your desktop provides, otherwise xterm.

## Install

Build first (see below). On the computer that uses the disks, as yourself:

```sh
./install.sh client --server desktop --server nas      # or: --key ~/.ssh/some_key
```

This installs the program, a service and the desktop entry. It saves each `--server` (as `remotedisk@HOST`, with the key) and creates the key if the file does not exist. Add servers later with `remotedisk add`; none is required. That is enough if you can log in to the other computer and type its sudo password now and then.

To use **any disk without a password there**, also install the server. It can be done over ssh:

```sh
./install.sh server --key ~/.ssh/remotedisk_ed25519.pub --on me@desktop
remotedisk connect remotedisk@desktop
```

Run it again with another `--key` to allow another key, and with `--uninstall` to remove everything. Both need systemd.

### Updating

```sh
./update.sh                     # git pull, build, update what is installed here
./update.sh --on me@desktop     # and the server on desktop
```

Keys, settings and saved computers stay. Mounted disks keep working, and use the new version once they are mounted again. `--no-pull` installs the files as they are.

`--on` logs in with your own account there, the one with sudo, not as `remotedisk`; that account only works for the disks. It runs everything there in `sh`, so any login shell is fine (fish too), and asks for a password at most once per server. A server with another processor needs its helper built first (`make helper TARGET=aarch64-unknown-linux-gnu`).

When this computer and a server run different versions, remotedisk says so when it connects (`Note: The remotedisk server on desktop is a different version...`). Update the one that is behind.

### The server service

`remotedisk-server.service` starts at boot. It opens no port: clients come in through the normal sshd, as the new account `remotedisk`, which has no password and accepts only the keys you gave. sshd ties those keys to one program that can list disks and use them, but gives no shell and no port forwarding.

File access has exactly the permissions of one ordinary user (`user=` in `/etc/remotedisk/server.conf`, you by default). But **treat the key like the root password of that computer**: exclusive mode gives access to whole disks, except the ones the system runs from, and so to everything on them. To take a key back, delete its line in `/var/lib/remotedisk/.ssh/authorized_keys`.

### The client service

A mounted disk stays mounted after you close remotedisk, until you unmount it, log out or restart. To have it back after that, keep it across boots: choose *Keep mounted across boots* after mounting, turn it on later under *Options* of a mounted disk (the main menu marks such disks `· kept`), or use `mount --save` or `remotedisk keep DIR`. The client service (`remotedisk.service`, a systemd user unit) then mounts it whenever you log in, as soon as the other computer can be reached, and again after that one has rebooted. A disk you unmount stays unmounted until the next login. `remotedisk saved` lists these mounts and `remotedisk forget DIR` removes one.

The installer turns the service on for every user; keeping a disk also turns it on for you, and `update.sh` restarts it and lists the disks you keep. It works for shared mode, with a key that needs no typing: one without a passphrase, or in an agent that the service can reach. When a disk cannot be kept, the menu says why: exclusive mode needs your sudo password here, an encrypted disk its passphrase, and a disk that is not mounted on the other computer needs the server service there (or sudo without a password). `journalctl --user -u remotedisk` shows what the service is waiting for. To mount at boot, before you log in, run `loginctl enable-linger`.

## Two modes

|  | Shared (default) | Exclusive |
|---|---|---|
| File system runs on | the remote computer | this computer |
| Remote can use the disk meanwhile | yes | no, its kernel refuses |
| Good for | everyday use | many small files, slow links |
| sudo password (never the remote one if the server is installed) | remote, only if the disk is not mounted there yet | both computers |
| Needs here | `fuse3` | the `nbd` kernel module |

**Shared** runs a small helper on the remote computer as your user there. The remote kernel makes all permission checks, so you can do exactly what your remote user can do. A disk that is not mounted yet gets mounted in a private namespace, which disappears by itself when the helper ends.

**Exclusive** sends disk blocks. The helper holds the device with `O_EXCL`, so the remote kernel rejects mounting or formatting it until you are done. If the disk is mounted there, remotedisk offers to unmount it (`--unmount-remote`) and mounts it again with the same options afterwards. It refuses disks the remote system runs from, swap, members of RAID or LVM, and LUKS volumes that are unlocked there.

A disk whose file system the remote computer does not recognize (or that has none) is listed as `unknown`, and only exclusive mode can use it, until someone mounts it there. This computer then gets the whole disk: if it recognizes the file system, it mounts it as usual; if not, you get the device itself (`/dev/nbdN`, owned by you until you unmount it), for example to run your own tools on it.

In both modes, files of your remote user appear as yours, even if the user IDs differ. Ownership on the disk is not changed. FAT, exFAT and NTFS have no owners, so everything on them is yours.

## Encrypted disks

A LUKS volume that is locked on the remote computer is listed as `LUKS`. Choose it, type its passphrase, and remotedisk unlocks it there for as long as it is mounted, in either mode. Afterwards it is locked again, also if the session ended in a crash. The passphrase goes through ssh to `cryptsetup`, never on a command line. This needs root there (sudo, or the server service) and `cryptsetup`, and cannot be mounted automatically at login. A volume that is already unlocked appears as the disk inside it.

To unlock it on this computer instead, so that the passphrase never reaches the remote computer, choose *Still locked* in the menu, or:

```sh
remotedisk mount --locked desktop /dev/sdc ~/secret
sudo cryptsetup open /dev/nbd0 secret    # or unlock it in your file manager
sudo mount /dev/mapper/secret /mnt
# ... and when finished:
sudo umount /mnt; sudo cryptsetup close secret
remotedisk unmount ~/secret
```

This is exclusive mode: the remote computer passes on the encrypted device as it is, and this computer gets it as `/dev/nbdN` (the note after mounting names it), owned by you until you unmount it. remotedisk refuses to unmount while it is still unlocked here, so close it first.

### When a disk stops working

If the connection of an exclusive disk ends while something here still uses it, for example a volume you unlocked on it yourself, the device dies under it: programs get errors and the file system turns read-only. That happens when remotedisk is stopped while it cannot unmount (logout, shutdown, a crash, or *Force*). Clean up with:

```sh
remotedisk recover          # lists what is broken, asks, then cleans up
```

or *Recover* in the menu, which appears only when there is something to recover. It unmounts what is mounted from the broken device, closes what is stacked on it (`cryptsetup`/LVM volumes), frees `/dev/nbdN`, and ends the disk's session on the remote computer, which would otherwise hold the disk there for a day. Whatever was written after the connection ended is lost already. Working mounts are left alone. It needs sudo here.

## When the connection drops

Programs wait, and carry on when it is back; nothing is lost or done twice. The remote helper keeps files open for 24 hours (`--grace`). While offline, Ctrl-C works in shared mode, and `unmount` refuses unless you use `--force`, which gives up unsent data. If your login needs a password, `status` says `needs login`: use `remotedisk reconnect` or the menu.

If this computer crashes, the helper on the other one also waits that long. `remotedisk sessions HOST --stop all` ends it right away.

## Good to know

* Shared mode sends writes in the background, like NFS. Errors such as a full disk are reported when the file is closed or synced, or at the next write.
* Shared mode notices changes made on the remote computer within a second (`--cache`). File locks only work between programs on the same computer.
* Exclusive mode maps your user and main group. Access through *other* groups of your remote user does not carry over.
* Do not suspend the remote computer while a disk is mounted.
* The remote computer needs Linux and `lsblk`. Unless you install the server, nothing is installed there: the helper is a static binary in `~/.cache/remotedisk` that is removed on unmount.

## Build

Needs Rust, a C compiler and ncurses.

```sh
git submodule update --init
make
```

`sudo make install` installs only the program, without services.

The remote computer may have another CPU: `make helper TARGET=aarch64-unknown-linux-gnu` (needs that Rust target and a linker for it).

## Tests

```sh
make check      # unit tests, seconds
make vmtest     # two virtual machines connected only by ssh
make vmtest T="exclusive network"
make vmtest T="service service2"   # install.sh and the services, with systemd
```

`make vmtest` needs `qemu`, KVM and about 6 GB of free memory, but no root and no downloads: the VMs boot from this computer's kernel and its `/usr`, read-only. The remote VM's firewall only accepts port 22. After each test, both VMs are checked for leftover mounts, files, processes and open ports.

## How it works

```
 programs ─ kernel ─┬─ /dev/fuse ─┐                          ┌─ files, as your user
                    └─ /dev/nbdN ─┴─ remotedisk ═ ssh ═ helper ┴─ block device, O_EXCL
```

* `crates/common/src/link.rs`: numbered messages that are kept until acknowledged and sent again after a reconnect.
* `crates/remotedisk/src/fuse.rs`: read-ahead, background writes, prefetched listings.
* `crates/helper/src/fs.rs`, `block.rs`, `nbd.rs`: remote files, remote device, local device.
* `crates/helper/src/server.rs`: the server service, and what a key may do.
* `crates/remotedisk/src/service.rs`: the client service.
* `libgoodtui`: the menus.
