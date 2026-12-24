#!/usr/bin/env bash
# Starts three servers: 2222 takes keys and passwords, 2223 only
# keyboard-interactive, 2224 passwords both ways. Each has its own log.
set -euo pipefail

printf 'mrx:%s\n' "$MRX_FIXTURE_PASSWORD" | chpasswd
unset MRX_FIXTURE_PASSWORD

install -d -o mrx -g mrx -m 700 /home/mrx/.ssh
cat /keys/*.pub >/home/mrx/.ssh/authorized_keys
chown mrx:mrx /home/mrx/.ssh/authorized_keys
chmod 600 /home/mrx/.ssh/authorized_keys

ssh-keygen -A

serve() { # port, options
    local port=$1 log=/logs/$1.log
    shift
    # The tests read the log as another user.
    install -m 644 /dev/null "$log"
    /usr/sbin/sshd -D -f /etc/ssh/sshd_fixture -p "$port" -E "$log" "$@" &
}

serve 2222 -o PasswordAuthentication=yes -o KbdInteractiveAuthentication=no
serve 2223 -o PasswordAuthentication=no -o KbdInteractiveAuthentication=yes -o PubkeyAuthentication=no
serve 2224 -o PasswordAuthentication=yes -o KbdInteractiveAuthentication=yes

# One server down is a broken fixture.
wait -n
exit 1
