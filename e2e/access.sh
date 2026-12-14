#!/usr/bin/env bash
# Run in an isolated disposable Debian container with NET_ADMIN and nftables.
set -euo pipefail
[[ -f /.dockerenv && ! -e /etc/tatu-ssh.nft && ! -e /etc/tatu-ssh.confirmed ]]
cp /fixtures/tatu-access /tmp/access
chmod +x /tmp/access
install -D -m 755 /tmp/access /usr/local/lib/tatu-access
export PATH=/tmp:$PATH
printf '#!/bin/sh\necho "port 2222"\n' >/tmp/sshd
printf '#!/bin/sh\necho "$@" > /tmp/timer\n' >/tmp/systemd-run
chmod +x /tmp/{sshd,systemd-run}
root_action() {
  result=$(bash /fixtures/tatu-root <<<"$1")
  [[ $result == 0 || $result == $'\n0' ]] || { echo "$result"; exit 1; }
}
root_action 'access-test 2222 192.0.2.1 2001:db8::/64'
access status | grep verified
nft list table inet tatu_ssh | grep 'dport 2222'
deadline=$(cut -d' ' -f2 /run/tatu-ssh.deadline)
grep "revert $deadline" /tmp/timer
if access confirm 1 || access test 2222 off; then exit 1; fi
access revert "$deadline"
if nft list table inet tatu_ssh 2>/dev/null; then exit 1; fi
access test 2222 192.0.2.1
root_action "access-confirm $(cut -d' ' -f2 /run/tatu-ssh.deadline)"
saved=/etc/tatu-ssh.nft
cp "$saved" /tmp/original.nft
rm "$saved"
access status | grep -x drift
if access test 2222 192.0.2.2; then exit 1; fi
access boot
nft list table inet tatu_ssh | grep 192.0.2.1
cp /tmp/original.nft "$saved"
access status | grep -x verified
access boot
access test 2222 192.0.2.2
access revert "$deadline"
[[ -s /run/tatu-ssh.deadline ]]
sed -i 's/192.0.2.1/192.0.2.9/g' "$saved"
access status | grep -x drift
if access confirm "$(cut -d' ' -f2 /run/tatu-ssh.deadline)"; then exit 1; fi
root_action "access-revert $(cut -d' ' -f2 /run/tatu-ssh.deadline)"
nft list table inet tatu_ssh | grep 192.0.2.1
access status | grep -x drift
access boot
nft list table inet tatu_ssh | grep 192.0.2.1
cp /tmp/original.nft "$saved"
access status | grep -x verified
access test 2222 off
access confirm "$(cut -d' ' -f2 /run/tatu-ssh.deadline)"
[[ ! -f $saved && ! -f /etc/tatu-ssh.confirmed ]]
if access test 2222 0.0.0.0/0 || access test 22 192.0.2.1; then exit 1; fi
echo passed
