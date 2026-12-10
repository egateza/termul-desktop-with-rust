# Server FTP/FTPS palsu untuk integration test termul-sftp (tests/vsftpd.rs). Sertifikatnya self-signed, dibuat saat build.
FROM alpine:3.20
RUN apk add --no-cache vsftpd openssl tini \
    && adduser -D dev && echo 'dev:password-palsu' | chpasswd \
    && openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj /CN=vsftpd-termul \
       -keyout /etc/ssl/private/vsftpd.key -out /etc/ssl/certs/vsftpd.crt
COPY mulai.sh /mulai.sh
# vsftpd sebagai PID 1 mewarisi proses sesi yatim lalu crash, jadi tini yang menjadi init.
ENTRYPOINT ["/sbin/tini", "--"]
CMD ["sh", "/mulai.sh"]
