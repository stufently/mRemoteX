#!/usr/bin/env bash
# Starts two servers that take the password: 2222 with PAM, 2227 without, so that nothing
# sets the locale there.
set -euo pipefail

printf 'mrx:%s\n' "$MRX_FIXTURE_PASSWORD" | chpasswd
unset MRX_FIXTURE_PASSWORD

ssh-keygen -A

/usr/sbin/sshd -D -e -f /etc/ssh/sshd_fixture -p 2222 -o UsePAM=yes &
/usr/sbin/sshd -D -e -f /etc/ssh/sshd_fixture -p 2227 -o UsePAM=no &

# One server down is a broken fixture.
wait -n
exit 1
