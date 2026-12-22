#!/bin/bash
# Init of the test VMs.
export PATH=/usr/bin
if [ "$1" != late ]; then
mount -t proc proc /proc; read -r cmdline < /proc/cmdline; name=${cmdline##*vmname=}; echo "$cmdline" | grep -q vminit=systemd && systemd=1
mount -t sysfs sys /sys; mount -t devtmpfs dev /dev
mkdir -p /dev/pts /dev/shm; mount -t devpts -o gid=5,mode=620,ptmxmode=666 devpts /dev/pts; mount -t tmpfs shm /dev/shm
mount -t tmpfs -o mode=755 run /run
chmod 1777 /tmp /var/tmp; ln -s /run /var/run
hostname "$name"; ln -s /proc/self/mounts /etc/mtab
cat > /etc/passwd <<X
root:x:0:0::/root:/bin/bash
nobody:x:65534:65534::/:/usr/bin/nologin
sshd:x:74:74::/:/usr/bin/nologin
X
cat > /etc/group <<X
root:x:0:
tty:x:5:
disk:x:6:
kvm:x:7:
sshd:x:74:
nobody:x:65534:
media:x:1500:bob
X
if [ "$name" = laptop ]; then
  me=alice; ip=10.9.0.1
  echo 'alice:x:1000:1000::/home/alice:/bin/bash' >> /etc/passwd; echo 'alice:x:1000:' >> /etc/group
else
  me=bob; ip=10.9.0.2
  echo 'bob:x:1001:1001::/home/bob:/bin/bash' >> /etc/passwd; echo 'bob:x:1001:' >> /etc/group
  # Same uid as alice on the laptop, but a different person.
  echo 'carol:x:1000:1000::/home/carol:/bin/bash' >> /etc/passwd; echo 'carol:x:1000:' >> /etc/group
fi
cp /seed/shadow /etc/shadow; chmod 600 /etc/shadow
cat > /etc/hosts <<X
127.0.0.1 localhost $name
10.9.0.1 laptop
10.9.0.2 desktop
X
printf 'passwd: files\ngroup: files\nshadow: files\nhosts: files\n' > /etc/nsswitch.conf
mkdir -p /etc/pam.d /etc/ssh /etc/udev /root
for s in sudo other sshd; do printf 'auth required pam_unix.so\naccount required pam_unix.so\nsession required pam_unix.so\n' > /etc/pam.d/$s; done
printf 'root ALL=(ALL) ALL\nalice ALL=(ALL) ALL\nbob ALL=(ALL) ALL\n' > /etc/sudoers; chmod 440 /etc/sudoers
ldconfig 2>/dev/null
mkdir -p /home/$me/.ssh /run/user/$(id -u $me)
echo 'echo "welcome to a chatty .bashrc"' > /home/$me/.bashrc
cp /seed/user /home/$me/.ssh/id_ed25519; cp /seed/user.pub /home/$me/.ssh/authorized_keys
echo "desktop,10.9.0.2 $(cut -d' ' -f1,2 /seed/host.pub)" > /home/$me/.ssh/known_hosts
printf 'Host desk\n  HostName desktop\n  User bob\n' > /home/$me/.ssh/config
chown -R $me:$me /home/$me /run/user/$(id -u $me); chmod 700 /home/$me /home/$me/.ssh /run/user/*; chmod 600 /home/$me/.ssh/*
if [ -n "$systemd" ]; then
  # Boot the real thing: units for our setup, sshd and the agent.
  mount -t tmpfs -o mode=755 local /usr/local; mkdir -p /usr/local/bin /usr/local/lib
  echo 0123456789abcdef0123456789abcdef > /etc/machine-id
  systemd-sysusers 2>/dev/null
  echo 'session optional pam_systemd.so' >> /etc/pam.d/sshd
  printf 'account required pam_unix.so\nsession required pam_unix.so\nsession optional pam_systemd.so\n' > /etc/pam.d/systemd-user
  mkdir -p /etc/systemd/system/multi-user.target.wants /home/$me/src
  cp -r /seed/install.sh /seed/update.sh /seed/README.md /seed/contrib /home/$me/src/; chmod +x /home/$me/src/install.sh /home/$me/src/update.sh; ln -s /opt/remotedisk /home/$me/src/build; chown -R $me:$me /home/$me/src
  u=/etc/systemd/system
  printf '[Service]\nType=oneshot\nRemainAfterExit=yes\nExecStart=/bin/bash /init late\n' > $u/vmsetup.service
  printf '[Unit]\nAfter=vmsetup.service\n[Service]\nExecStart=%s -D\nKillMode=process\n' "$(command -v sshd)" > $u/sshd.service
  printf '[Unit]\nAfter=vmsetup.service sshd.service systemd-logind.service\n[Service]\nExecStart=/usr/bin/python3 /seed/agent.py\n' > $u/agent.service
  ws="vmsetup agent"; [ "$name" = desktop ] && ws="$ws sshd"
  for w in $ws; do ln -s $u/$w.service $u/multi-user.target.wants/; done
  ln -s /usr/lib/systemd/system/multi-user.target $u/default.target
  exec /usr/lib/systemd/systemd
fi
fi
read -r cmdline < /proc/cmdline; name=${cmdline##*vmname=}; echo "$cmdline" | grep -q vminit=systemd && systemd=1
[ "$name" = desktop ] && me=bob ip=10.9.0.2 || me=alice ip=10.9.0.1
modprobe virtio_net
[ -n "$systemd" ] || /usr/lib/systemd/systemd-udevd --daemon 2>/dev/null; udevadm trigger; udevadm settle
ip link set lo up
nic=$(ls /sys/class/net | grep -v lo | head -1); echo "$nic" > /run/nic
ip addr add $ip/24 dev $nic; ip link set $nic up
nft -f - <<X
table inet fw {
  chain in { type filter hook input priority 0; policy drop;
    iif lo accept
    ct state established,related accept
    meta l4proto { icmp, icmpv6 } accept
    $([ "$name" = desktop ] && echo 'tcp dport 22 accept')
    counter name rejected drop
  }
  counter rejected { }
}
X
if [ "$name" = desktop ]; then
  pam=no; [ -n "$systemd" ] && pam=yes
  cp /seed/host /etc/ssh/key; chmod 600 /etc/ssh/key
  printf 'HostKey /etc/ssh/key\nUsePAM %s\nPasswordAuthentication yes\nMaxSessions 10\n' "$pam" > /etc/ssh/sshd_config
  mkdir -p /srv/media; mount -o noatime /dev/vdb /srv/media
  swapon /dev/disk/by-id/virtio-disk3
  [ -n "$systemd" ] || $(command -v sshd)
fi
[ -n "$systemd" ] && exit 0
python3 /seed/agent.py
echo "agent ended"; exec sleep infinity
