# Server OpenSSH untuk integration test. Password dan key di sini palsu dan dibuat ulang setiap image dibangun.
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends openssh-server procps sudo \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir -p /run/sshd /keys \
 && useradd -m -s /bin/bash dev \
 && echo 'dev:password-palsu' | chpasswd \
 && echo 'dev ALL=(ALL) ALL' > /etc/sudoers.d/dev && chmod 440 /etc/sudoers.d/dev \
 && ssh-keygen -q -t ed25519 -N '' -f /keys/ed25519 \
 && ssh-keygen -q -t ed25519 -N 'passphrase-palsu' -f /keys/ed25519_terkunci \
 && ssh-keygen -q -t ecdsa -N '' -f /keys/ecdsa \
 && ssh-keygen -q -t rsa -b 2048 -N '' -f /keys/rsa \
 && ssh-keygen -q -t rsa -b 2048 -m PEM -N '' -f /keys/rsa_pem \
 && ssh-keygen -q -t ed25519 -N '' -f /keys/asing \
 && install -d -m 700 -o dev -g dev /home/dev/.ssh \
 && cat /keys/ed25519.pub /keys/ed25519_terkunci.pub /keys/ecdsa.pub /keys/rsa.pub /keys/rsa_pem.pub \
      > /home/dev/.ssh/authorized_keys \
 && chown dev:dev /home/dev/.ssh/authorized_keys
COPY mulai.sh /mulai.sh
CMD ["sh", "/mulai.sh"]
