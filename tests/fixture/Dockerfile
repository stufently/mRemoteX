FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd

# putty-tools makes the .ppk test keys. The host keys of the package go away:
# entrypoint.sh makes new ones in each container. A wrong password does not cost two seconds here.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        busybox fish htop libpam-google-authenticator openssh-server putty-tools tcsh tmux vim \
    && rm -rf /var/lib/apt/lists/* /etc/ssh/ssh_host_* \
    && mkdir -p /run/sshd \
    && useradd --create-home --shell /bin/bash mrx \
    && groupadd shared && usermod --append --groups shared mrx \
    && install -d -o mrx -g mrx /home/mrx/of-root \
    && echo '{}' >/home/mrx/of-root/settings.json \
    && chmod 666 /home/mrx/of-root/settings.json \
    && useradd --create-home --shell /usr/bin/fish mrx-fish \
    && useradd --create-home --shell /bin/tcsh mrx-tcsh \
    && sed '/^@include common-auth/a auth required pam_google_authenticator.so' \
        /etc/pam.d/sshd >/etc/pam.d/sshd-code \
    && grep -q pam_google_authenticator /etc/pam.d/sshd-code \
    && sed -i 's/pam_unix.so nullok/& nodelay/' /etc/pam.d/common-auth \
    && grep -q nodelay /etc/pam.d/common-auth

# This Ubuntu has coreutils in Rust, one big program that takes 3 to 10 ms to start. Here are those of
# GNU under their own names, which most servers have: 1 ms.
RUN mkdir /opt/gnu \
    && for tool in /usr/bin/gnu*; do ln -s "$tool" "/opt/gnu/${tool#/usr/bin/gnu}"; done \
    && /opt/gnu/cat --version | grep -q GNU

COPY sshd_config /etc/ssh/sshd_fixture
COPY --chmod=755 entrypoint.sh make-keys.sh /usr/local/bin/

ENTRYPOINT ["entrypoint.sh"]
