# Satu sshd per cara login. Port 2299 tidak dipetakan ke host, jadi hanya terjangkau lewat jump host.
set -e

# mulai <port> <password> <keyboard-interactive> <publickey> [baris config tambahan]
mulai() {
    cat > "/tmp/sshd_$1" <<EOF
UsePAM yes
PidFile none
# Supaya test bisa membaca request yang diterima server, misalnya "rtype keepalive@termul".
LogLevel DEBUG1
PasswordAuthentication $2
KbdInteractiveAuthentication $3
PubkeyAuthentication $4
$5
EOF
    /usr/sbin/sshd -f "/tmp/sshd_$1" -p "$1" -E "/tmp/sshd_$1.log"
}

SFTP="Subsystem sftp internal-sftp"
mulai 2201 yes no no "$SFTP"
mulai 2202 no yes no
# Satu shell atau SFTP per koneksi.
mulai 2203 no no yes "$SFTP
MaxSessions 1"
mulai 2204 yes no yes "AuthenticationMethods publickey,password"
# Tanpa rename yang menimpa, seperti server SFTP selain OpenSSH.
mulai 2205 yes no no "AllowTcpForwarding no
Subsystem sftp internal-sftp -P posix-rename"
mulai 2299 no no yes

echo siap
exec sleep infinity
