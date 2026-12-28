#!/usr/bin/env bash
# Starts six servers: 2222 takes keys and passwords, 2223 only
# keyboard-interactive, 2224 passwords both ways, 2225 wants a password and then a
# one-time code, 2226 has room for one channel, 2227 works without PAM. Each has its own log.
# The users mrx-fish and mrx-tcsh have these login shells and the same password.
set -euo pipefail

for user in mrx mrx-fish mrx-tcsh; do
    printf '%s:%s\n' "$user" "$MRX_FIXTURE_PASSWORD"
done | chpasswd
unset MRX_FIXTURE_PASSWORD

# A secret that nobody uses, an option and one spare code: it is good for one login.
secret=$(od -An -N20 -tx1 /dev/urandom | tr -d ' \n' | tr '0-9a-f' 'A-P')
printf '%s\n" WINDOW_SIZE 3\n%s\n' "$secret" "$MRX_FIXTURE_CODE" \
    | install -o mrx -g mrx -m 400 /dev/stdin /home/mrx/.google_authenticator
unset MRX_FIXTURE_CODE secret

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
serve 2225 -o PasswordAuthentication=no -o KbdInteractiveAuthentication=yes -o PubkeyAuthentication=no \
    -o PAMServiceName=sshd-code
serve 2226 -o PasswordAuthentication=yes -o KbdInteractiveAuthentication=no -o MaxSessions=1
serve 2227 -o PasswordAuthentication=yes -o KbdInteractiveAuthentication=no -o UsePAM=no

# One server down is a broken fixture.
wait -n
exit 1
