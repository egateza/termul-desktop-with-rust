# Satu vsftpd per cara menyambung. Port passive dipetakan ke nomor yang sama di host.
set -e

# mulai <port> <passive awal> <passive akhir> [baris config tambahan]
mulai() {
    cat > "/etc/vsftpd/$1.conf" <<CONF
listen=YES
listen_port=$1
background=NO
seccomp_sandbox=NO
anonymous_enable=NO
local_enable=YES
write_enable=YES
chmod_enable=YES
local_umask=022
pasv_enable=YES
pasv_min_port=$2
pasv_max_port=$3
rsa_cert_file=/etc/ssl/certs/vsftpd.crt
rsa_private_key_file=/etc/ssl/private/vsftpd.key
$4
CONF
    vsftpd "/etc/vsftpd/$1.conf" &
}

# Seperti bawaan vsftpd: kanal data wajib melanjutkan sesi TLS kanal kontrol.
TLS="ssl_enable=YES
force_local_logins_ssl=YES
force_local_data_ssl=YES
require_ssl_reuse=YES"
mulai 2121 30100 30103 "$TLS"
mulai 9990 30104 30107 "$TLS
implicit_ssl=YES"
mulai 2122 30108 30111 "ssl_enable=NO"

sleep 1
echo siap
wait
