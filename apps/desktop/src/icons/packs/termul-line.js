// Salinan dari prototyper termul-icon-pack (packs/termul-line.js). Ubah di sana dulu, lalu salin ulang.
// Termul Line: ikon garis tipis, grid 24, area gambar 3.5 sampai 20.5.
// Sisi lurus utama diletakkan di koordinat .5 supaya garis tipis jatuh tepat di piksel pada ukuran 24.
// Bagian "aksen" adalah bagian yang bekerja di ikon itu (prompt, arah data, status);
// ikut warna ikon secara bawaan dan bisa diberi warna kedua.
import { p, r, c, dot, accent as a } from './shapes.js';

const WINDOW = r(3.5, 4.5, 17, 15, 2.5);
const FOLDER = p('M3.5 17.5v-11a2 2 0 0 1 2-2h3.7a2 2 0 0 1 1.5.7l1.1 1.3h6.7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z');
const FILE = p('M13.5 3.5h-6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-10z') + p('M13.5 3.5v3a2 2 0 0 0 2 2h3');
const CLOUD = p('M7 18.5a4.5 4.5 0 0 1-.6-8.96 6 6 0 0 1 11.5 1.5A3.8 3.8 0 0 1 17.5 18.5z');
const ARCH = p('M3.5 19.5V12a8.5 8.5 0 0 1 17 0v7.5') + p('M7.5 19.5V12a4.5 4.5 0 0 1 9 0v7.5') + p('M2.5 19.5h5M16.5 19.5h5');
const RING = c(12, 12, 8.5);
// Nyala api: bentuk luar dan inti. Juga dipakai Termul Flat.
export const FLAME = 'M12 21.5a7 7 0 0 1-7-7c0-3.2 2-5.3 3.5-7 .3 1.8 1.2 3 2.5 3.5C11 7.5 12.5 4.8 14.5 2.5c.3 3 1.8 4.8 3 6.5a8.3 8.3 0 0 1 1.5 5.5 7 7 0 0 1-7 7z';
export const FLAME_CORE = 'M12 18.75a3 3 0 0 1-3-3c0-1.9 1.4-3 2.6-4.5.2 1.3.8 2 1.6 2.4.3-.7.4-1.3.4-2 1.4 1.2 2.4 2.6 2.4 4.1A4 4 0 0 1 12 18.75z';
export const FIRE = '#e0262f';
export const EMBER = '#ff8f80';
// Strike memakai versi flat berwarna (permintaan pengguna): warna tetap, tidak ikut warna teks atau "Dua warna".
// Bentuk logo OS yang disederhanakan (dipakai juga oleh Termul Flat). Bukan logo resmi.
export const LOGO = {
  tux: 'M12 3.5c-2.5 0-4 2-4 4.5v2.5c-1.6 1.8-3 3.9-3 6.2 0 2 2 2.8 4 2.8h6c2 0 4-.8 4-2.8 0-2.3-1.4-4.4-3-6.2V8c0-2.5-1.5-4.5-4-4.5z',
  tuxBelly: 'M8.5 18.5c-.7-1.1-1-2.3-1-3.6 0-2.4 2-4.4 4.5-4.4s4.5 2 4.5 4.4c0 1.3-.3 2.5-1 3.6',
  debian: 'M14.5 18.5A7 7 0 1 1 18.5 11c0 3.3-2.4 5.5-5.5 5.5A4.5 4.5 0 0 1 8.5 12 3.5 3.5 0 0 1 12 8.5a2.5 2.5 0 0 1 2.5 2.5',
  hatCrown: 'M6.5 13l1.3-5.6a2 2 0 0 1 2.5-1.5L12 6.5l1.7-.6a2 2 0 0 1 2.5 1.5L17.5 13z',
  hatBrim: 'M2.5 13.5c1.8 3 5.5 4.5 10 4.5 4.3 0 7.3-1.3 9-3.5-1-1.2-2.5-1.7-4-1.5-3.5 1.2-7.5 1.2-11 0-1.5-.2-3 .1-4 .5z',
  arch: 'M12 3L3 21c3-2 5.8-3.5 8.3-3.8-.4-2.8.3-5.2.7-6.2.4 1 1.1 3.4.7 6.2 2.5.3 5.3 1.8 8.3 3.8z',
  hexagon: 'M12 2.5l8.5 4.9v9.2L12 21.5l-8.5-4.9V7.4z',
  mountains: 'M6 16l4-4.5 2 2.3 2.2-3 3.8 5.2z',
  horns: 'M5.5 9C4 7 3.6 4.8 4.2 3.5c1.6.3 3.2 1.6 4.3 3.2M18.5 9c1.5-2 1.9-4.2 1.3-5.5-1.6.3-3.2 1.6-4.3 3.2',
  gecko: 'M3.5 14c0-4.4 3.8-7.5 9-7.5 4.4 0 8 2.7 8 6.5 0 2.4-1.7 4-4 4H11a2 2 0 0 0 0 4h1.5v1.5H11a3.5 3.5 0 0 1-3.3-4.7C5.3 17.2 3.5 15.9 3.5 14z',
  apple: 'M12 7.5c1-1 2.3-1.5 3.6-1.3 1.6.2 2.7 1 3.4 2.1-2.6 1.6-2.2 5.5.5 6.6-.8 2.2-2.3 4.6-4 4.6-1.2 0-1.8-.7-3.5-.7s-2.3.7-3.5.7c-2 0-4.5-3.6-4.5-7.5 0-3.2 2-5.5 4.5-5.5 1.3 0 2.5.8 3.5 1z',
  appleLeaf: 'M12 6.5c0-1.7 1.2-3 2.8-3.2.1 1.7-1.1 3.1-2.8 3.2z',
  berry: 'M12 8.5c3.3 0 5.5 2.4 5.5 5.5 0 3.6-2.8 6.5-5.5 6.5S6.5 17.6 6.5 14c0-3.1 2.2-5.5 5.5-5.5z',
  berryLeaves: 'M12 8.5C10.5 5.5 8 4 5.5 4.5c.5 2.5 3 4 6.5 4zM12 8.5c1.5-3 4-4.5 6.5-4-.5 2.5-3 4-6.5 4z',
  whale: 'M2.5 12.5h16c.7-1.5 1.8-2.2 3-2.2-.1 1.5-.9 2.5-2 2.8-.8 3.9-4.4 6.4-9.5 6.4-4.5 0-7-2.8-7.5-7z',
};
export const BERRY_SEEDS = [[9.75, 12.5], [14.25, 12.5], [12, 14.75], [9.75, 17], [14.25, 17]];
export const UBUNTU_DOTS = [[17.5, 12], [9.25, 7.24], [9.25, 16.76]];
export const WINDOWS_PANES = [[3.5, 3.5], [12.75, 3.5], [3.5, 12.75], [12.75, 12.75]];
export const DOCKER_BOXES = [[5, 8.5], [8.5, 8.5], [12, 8.5], [8.5, 5], [12, 5]];
const FLAT_STRIKE =`<g stroke="none"><path fill="${FIRE}" stroke="${FIRE}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" d="${FLAME}"/><path fill="${EMBER}" d="${FLAME_CORE}"/></g>`;
const EYE =p('M2.5 12c2-4 5.3-6.5 9.5-6.5s7.5 2.5 9.5 6.5c-2 4-5.3 6.5-9.5 6.5S4.5 16 2.5 12z');

const icon = (name, label, tags, ...parts) => ({ name, label, tags, body: parts.join('') });

export default {
  id: 'termul-line',
  name: 'Termul Line',
  description: 'Garis tipis dengan ujung membulat untuk seluruh antarmuka Termul.',
  prefix: 'termul',
  grid: 24,
  mode: 'stroke',
  stroke: 1.25,
  accent: '#f0b34a', // Kuning icon aplikasi. Di app, warnanya diatur --icon-accent di styles.css.
  groups: [
    {
      id: 'terminal',
      name: 'Terminal',
      icons: [
        icon('terminal', 'Terminal', 'shell konsol console', WINDOW, a(p('M7.5 9.5l3 2.5-3 2.5')), p('M12.5 15.5h4')),
        icon('terminal-integrated', 'Terminal terintegrasi', 'integrated editor ide vscode panel', r(3.5, 3.5, 17, 17, 2.5), p('M3.5 12.5h17M7.5 6.5h5M7.5 9.5h8'), a(p('M7 15l1.75 1.5L7 18')), p('M11.5 18h4')),
        icon('terminal-read', 'Baca terminal', 'integrated deteksi scan tangkap capture', p('M3.5 8V6A2.5 2.5 0 0 1 6 3.5h2M16 3.5h2A2.5 2.5 0 0 1 20.5 6v2M20.5 16v2a2.5 2.5 0 0 1-2.5 2.5h-2M8 20.5H6A2.5 2.5 0 0 1 3.5 18v-2'), a(p('M8 9l3.5 3L8 15')), p('M13 15.5h3.5')),
        icon('terminal-new', 'Terminal baru', 'tambah add sesi', p('M20.5 11.5V7A2.5 2.5 0 0 0 18 4.5H6A2.5 2.5 0 0 0 3.5 7v10A2.5 2.5 0 0 0 6 19.5h6.5'), p('M7.5 9.5l3 2.5-3 2.5'), a(p('M18 14.5v6M15 17.5h6'))),
        icon('prompt', 'Prompt', 'perintah command cli', p('M5.5 6.5l6 5.5-6 5.5'), a(p('M13.5 18.5h6'))),
        icon('tab-new', 'Tab baru', 'tambah add', WINDOW, p('M3.5 9.5h17M10.5 4.5v5'), a(p('M12 12v5M9.5 14.5h5'))),
        icon('split-right', 'Bagi ke kanan', 'split pane kolom vertikal', WINDOW, p('M12 4.5v15M6.5 9l2 1.75-2 1.75'), a(p('M15 9l2 1.75-2 1.75'))),
        icon('split-down', 'Bagi ke bawah', 'split pane baris horizontal', WINDOW, p('M3.5 12h17M6.5 6.75l1.75 1.5-1.75 1.5'), a(p('M6.5 14.25l1.75 1.5-1.75 1.5'))),
        icon('split-grid', 'Empat panel', 'split pane layout tata letak', WINDOW, p('M12 4.5v15M3.5 12h17')),
        icon('broadcast', 'Ketik ke semua', 'broadcast input multi sesi', p('M3.5 8.5L7 12l-3.5 3.5M10 12h7.5M14 12V7.5a2 2 0 0 1 2-2h1.5M14 12v4.5a2 2 0 0 0 2 2h1.5'), a(c(19, 5.5, 1.5)), a(c(19, 12, 1.5)), a(c(19, 18.5, 1.5))),
        icon('snippet', 'Snippet', 'kode perintah tersimpan script', p('M8 4.5H7a2 2 0 0 0-2 2v3.25A2.25 2.25 0 0 1 2.75 12 2.25 2.25 0 0 1 5 14.25v3.25a2 2 0 0 0 2 2h1'), p('M16 4.5h1a2 2 0 0 1 2 2v3.25A2.25 2.25 0 0 0 21.25 12 2.25 2.25 0 0 0 19 14.25v3.25a2 2 0 0 1-2 2h-1'), a(p('M10.25 9.5l3.5 2.5-3.5 2.5'))),
        icon('history', 'Riwayat', 'history waktu log', p('M4.58 9A8 8 0 1 1 4.02 12.5M4.5 4.5V9H9'), a(p('M12 7.5V12l3 2'))),
        icon('clear', 'Bersihkan layar', 'clear hapus eraser', p('M8.5 19.5l-4.3-4.3a1.7 1.7 0 0 1 0-2.4l8.6-8.6a1.7 1.7 0 0 1 2.4 0l4.6 4.6a1.7 1.7 0 0 1 0 2.4l-8.3 8.3zM8.5 8.5l7 7'), a(p('M14.5 19.5h6'))),
      ],
    },
    {
      id: 'ssh',
      name: 'Koneksi SSH',
      icons: [
        icon('ssh', 'Sesi SSH', 'secure shell aman terminal', p('M20.5 9.5V7A2.5 2.5 0 0 0 18 4.5H6A2.5 2.5 0 0 0 3.5 7v10A2.5 2.5 0 0 0 6 19.5h5.5M7.5 9l3 2.5-3 2.5'), a(r(14.5, 15.5, 7, 5, 1.25)), a(p('M16 15.5V14a2 2 0 0 1 4 0v1.5'))),
        icon('host', 'Host', 'server mesin remote', r(3.5, 4.5, 17, 6, 2), r(3.5, 13.5, 17, 6, 2), p('M11.5 7.5H17M11.5 16.5H17'), a(dot(7, 7.5)), a(dot(7, 16.5))),
        icon('host-add', 'Tambah host', 'server baru', r(3.5, 4.5, 17, 6, 2), p('M12.5 19.5h-7a2 2 0 0 1-2-2v-2a2 2 0 0 1 2-2h7'), dot(7, 7.5), dot(7, 16.5), a(p('M18 14v6M15 17h6'))),
        icon('connect', 'Sambungkan', 'connect plug colok', p('M2 12h3M10 6.5H9a4 4 0 0 0-4 4v3a4 4 0 0 0 4 4h1zM22 12h-3M14 6.5h1a4 4 0 0 1 4 4v3a4 4 0 0 1-4 4h-1z'), a(p('M10 10h4M10 14h4'))),
        icon('disconnect', 'Putuskan', 'disconnect unplug cabut', p('M1.5 12h2M8.5 6.5h-1a4 4 0 0 0-4 4v3a4 4 0 0 0 4 4h1zM8.5 10H11M8.5 14H11M22.5 12h-2M15.5 6.5h1a4 4 0 0 1 4 4v3a4 4 0 0 1-4 4h-1z'), a(p('M13 3.5L12 6M12 18l-1 2.5'))),
        icon('reconnect', 'Sambungkan ulang', 'reconnect retry coba lagi', p('M4.14 10.5A8 8 0 0 1 18.93 8M19.5 4v4h-4M19.86 13.5A8 8 0 0 1 5.07 16M4.5 20v-4h4'), a(dot(12, 12, 1.5))),
        icon('session-live', 'Sesi aktif', 'live signal sinyal online', p('M8.5 8.5a4.95 4.95 0 0 0 0 7M15.5 8.5a4.95 4.95 0 0 1 0 7M5.6 5.6a9.05 9.05 0 0 0 0 12.8M18.4 5.6a9.05 9.05 0 0 1 0 12.8'), a(dot(12, 12, 1.5))),
        icon('jump-host', 'Jump host', 'bastion proxyjump lompat', c(5, 17.5, 2), a(c(12, 17.5, 2)), c(19, 17.5, 2), p('M5 12.5V10a3.5 3.5 0 0 1 7 0v2.5M12 10a3.5 3.5 0 0 1 7 0v2.5M17 10.5l2 2 2-2')),
        icon('key', 'Kunci SSH', 'key private public identity', c(8, 16, 4.5), p('M11.18 12.82L20 4'), a(p('M17 7l2.5 2.5M14 10l2 2')), dot(8, 16)),
        icon('fingerprint', 'Sidik jari host', 'fingerprint known hosts verifikasi', p('M6 18.5c.9-2 1.25-4 1.25-6.5a4.75 4.75 0 0 1 9.5 0c0 2.8-.3 5.4-1.1 8M3.9 14.5c.2-.8.35-1.6.35-2.5a7.75 7.75 0 0 1 13-5.75M19.2 9.2c.4.9.55 1.8.55 2.8 0 2-.1 3.9-.5 5.75'), a(p('M12 11.75c0 3.4-.6 6.3-1.9 9'))),
        icon('password', 'Kata sandi', 'password passphrase login', r(2.5, 7.5, 19, 9, 2.5), dot(6.75, 12), dot(10.25, 12), dot(13.75, 12), a(p('M17.5 10v4'))),
        icon('lock', 'Terkunci', 'lock aman vault', r(5.5, 10.5, 13, 10, 2.5), p('M8.5 10.5v-3a3.5 3.5 0 0 1 7 0v3'), a(p('M12 14.5v2'))),
        icon('unlock', 'Terbuka', 'unlock buka vault', r(5.5, 10.5, 13, 10, 2.5), p('M8.5 10.5V7a3.5 3.5 0 0 1 6.8-1.2'), a(p('M12 14.5v2'))),
        icon('trusted', 'Host tepercaya', 'shield trusted known aman', p('M12 3.5L19 6v5.5c0 4.3-2.8 7.4-7 9-4.2-1.6-7-4.7-7-9V6z'), a(p('M8.75 12L11 14.25l4.25-4.5'))),
        icon('latency', 'Latensi', 'ping pulse respons', p('M3 12h4l2.5-6.5 5 13L17 12h1.5'), a(dot(20.5, 12, 1.1))),
        icon('user', 'Pengguna', 'user identity akun', c(12, 8, 4), p('M4.5 20c.6-3.8 3.6-6 7.5-6s6.9 2.2 7.5 6')),
      ],
    },
    {
      id: 'sftp',
      name: 'SFTP & file',
      icons: [
        // SFTP = folder + gembok (aman lewat SSH); FTP = folder tanpa gembok.
        icon('sftp', 'SFTP', 'sftp folder transfer remote aman secure ssh enkripsi', p('M12 19.5H5.5a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2h3.7a2 2 0 0 1 1.5.7l1.1 1.3h6.7a2 2 0 0 1 2 2v3'), p('M7.75 16v-5.5L6 12.25M11.75 10v5.5l1.75-1.75'), a(r(14.5, 15.5, 7, 5, 1.25)), a(p('M16 15.5V14a2 2 0 0 1 4 0v1.5'))),
        icon('ftp', 'FTP', 'ftp folder transfer remote tanpa enkripsi tidak aman', FOLDER, a(p('M9.75 16v-5.5L8 12.25M14.25 10v5.5L16 13.75'))),
        icon('folder', 'Folder', 'direktori directory', FOLDER),
        icon('folder-open', 'Folder terbuka', 'direktori open', p('M3.5 17V6.5a2 2 0 0 1 2-2h3.7a2 2 0 0 1 1.5.7l1.1 1.3h4.7a2 2 0 0 1 2 2v1'), p('M3.7 18.3l2.5-7.4a2 2 0 0 1 1.9-1.4h11.6a1.5 1.5 0 0 1 1.4 2l-2.2 6.6a2 2 0 0 1-1.9 1.4H5.5a2 2 0 0 1-2-2V17')),
        icon('folder-remote', 'Folder remote', 'direktori server mount', FOLDER, a(c(9, 13, 1.25)), a(c(15, 13, 1.25)), a(p('M10.25 13h3.5'))),
        icon('folder-add', 'Folder baru', 'mkdir tambah', FOLDER, a(p('M12 10.5v5M9.5 13h5'))),
        icon('folder-up', 'Folder induk', 'parent naik atas', FOLDER, a(p('M12 16v-6M9.5 12.5L12 10l2.5 2.5'))),
        icon('file', 'File', 'berkas dokumen', FILE),
        icon('file-text', 'File teks', 'berkas log txt', FILE, a(p('M9 12.5h6M9 16h4'))),
        icon('file-code', 'File kode', 'berkas script', FILE, a(p('M10.5 12.5l-2 2 2 2M13.5 12.5l2 2-2 2'))),
        icon('file-key', 'File kunci', 'berkas pem ppk identity', FILE, a(c(10, 15.75, 1.75)), a(p('M11.24 14.51L14.5 11.25M13.25 12.5l1.25 1.25'))),
        icon('symlink', 'Symlink', 'tautan link pintasan', FILE, a(p('M9 17v-1.5a2 2 0 0 1 2-2h4M13 11.5l2 2-2 2'))),
        icon('upload', 'Unggah', 'upload put kirim', p('M3.5 15.5v2a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-2'), a(p('M12 15.5V4M7.5 8.5L12 4l4.5 4.5'))),
        icon('download', 'Unduh', 'download get ambil', p('M3.5 15.5v2a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-2'), a(p('M12 3.5V15M7.5 10.5L12 15l4.5-4.5'))),
        icon('transfer', 'Transfer', 'dua arah sync kirim', p('M4 8.5h15.5M15.5 4.5l4 4-4 4'), a(p('M20 15.5H4.5M8.5 11.5l-4 4 4 4'))),
        icon('transfer-queue', 'Antrean transfer', 'queue daftar progres', p('M9.5 6.5h11M9.5 12h11M9.5 17.5h11'), a(p('M5 4v5M3.25 7.25L5 9l1.75-1.75')), dot(5, 12.5), dot(5, 17.5)),
        icon('permissions', 'Izin file', 'chmod rwx 755 hak akses', r(3.5, 3.5, 17, 17, 2.5), a(dot(8, 8)), a(dot(12, 8)), a(dot(16, 8)), a(dot(8, 12)), a(dot(16, 12)), a(dot(8, 16)), a(dot(16, 16)), p('M11.25 12h1.5M11.25 16h1.5')),
        icon('disk', 'Disk', 'drive penyimpanan storage', p('M6.2 5.9l-2.7 8.6v3a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-3l-2.7-8.6a2 2 0 0 0-1.9-1.4H8.1a2 2 0 0 0-1.9 1.4zM3.5 14.5h17M7 17h4'), a(dot(16.75, 17))),
      ],
    },
    {
      id: 'tunnel',
      name: 'Tunnel & jaringan',
      icons: [
        icon('tunnel', 'Tunnel', 'port forwarding terowongan', ARCH, a(p('M12 19.5V12M10 14l2-2 2 2'))),
        icon('tunnel-closed', 'Tunnel tertutup', 'mati stop off', ARCH, a(p('M10.25 13.25l3.5 3.5M13.75 13.25l-3.5 3.5'))),
        icon('forward-local', 'Forward lokal', 'ssh -L local port', p('M7.5 6.5h9M7.5 17.5h9'), c(4.5, 12, 2), a(p('M9 12h12M17.5 8.5L21 12l-3.5 3.5'))),
        icon('forward-remote', 'Forward remote', 'ssh -R reverse port', p('M7.5 6.5h9M7.5 17.5h9'), c(19.5, 12, 2), a(p('M15 12H3M6.5 8.5L3 12l3.5 3.5'))),
        icon('forward-dynamic', 'Forward dinamis', 'ssh -D socks proxy', c(4.5, 12, 2), p('M6.5 12h5'), a(p('M11.5 12c3 0 3-6 6-6h3M11.5 12h9M11.5 12c3 0 3 6 6 6h3M18.75 4.25L20.5 6l-1.75 1.75M18.75 10.25L20.5 12l-1.75 1.75M18.75 16.25L20.5 18l-1.75 1.75'))),
        icon('port', 'Port', 'ethernet lan soket', r(3.5, 3.5, 17, 17, 2.5), p('M7.5 16.5v-6H10V8h4v2.5h2.5v6z'), a(p('M10 16.5V14M12 16.5V14M14 16.5V14'))),
        icon('proxy', 'Proxy', 'perantara gateway', a(r(8.5, 8.5, 7, 7, 2)), p('M2.5 12h6M15.5 12h6M19 9.5l2.5 2.5-2.5 2.5')),
        icon('route', 'Rute', 'route jalur hop', c(5.5, 18.5, 2), a(c(18.5, 5.5, 2)), p('M7.5 18.5h7a3.25 3.25 0 0 0 0-6.5h-5a3.25 3.25 0 0 1 0-6.5h7')),
        icon('network', 'Jaringan', 'network topologi lan', a(c(12, 5.5, 2)), c(5.5, 18.5, 2), c(18.5, 18.5, 2), p('M12 7.5V12M5.5 16.5V14a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v2.5')),
        icon('localhost', 'Komputer ini', 'local laptop localhost', r(4.5, 4.5, 15, 11, 2), p('M2.5 18.5h19'), a(p('M10.5 7.5L13.5 10l-3 2.5'))),
        icon('internet', 'Internet', 'globe web dunia', RING, p('M3.5 12h17M12 3.5c2.4 2.4 3.6 5.2 3.6 8.5s-1.2 6.1-3.6 8.5c-2.4-2.4-3.6-5.2-3.6-8.5s1.2-6.1 3.6-8.5z')),
        icon('cloud', 'Cloud', 'awan vps', CLOUD),
        icon('firewall', 'Firewall', 'tembok aturan blokir', r(3.5, 4.5, 17, 15, 2), p('M3.5 9.5h17M3.5 14.5h17M9 4.5v5M15 4.5v5M12 9.5v5M9 14.5v5M15 14.5v5')),
        icon('bandwidth', 'Bandwidth', 'kecepatan trafik statistik', p('M4.5 19.5v-4M9.5 19.5V12M14.5 19.5V8.5'), a(p('M19.5 19.5v-15'))),
      ],
    },
    {
      id: 'status',
      name: 'Status',
      icons: [
        icon('success', 'Berhasil', 'connected tersambung ok', RING, a(p('M8.25 12.25l2.5 2.5 5-5.25'))),
        icon('error', 'Gagal', 'error putus', RING, a(p('M9.25 9.25l5.5 5.5M14.75 9.25l-5.5 5.5'))),
        icon('warning', 'Peringatan', 'warning awas', p('M10.3 5l-7 12A2 2 0 0 0 5 20h14a2 2 0 0 0 1.7-3l-7-12a2 2 0 0 0-3.4 0z'), a(p('M12 9.5V14')), a(dot(12, 16.75))),
        icon('info', 'Informasi', 'info bantuan', RING, a(p('M12 11v5.5')), a(dot(12, 7.75))),
        icon('loading', 'Memproses', 'connecting menyambung spinner', a(p('M12 3.5a8.5 8.5 0 0 1 8.5 8.5')), p('M18 18a8.5 8.5 0 0 1-12 0M3.5 12A8.5 8.5 0 0 1 6 6')),
        icon('paused', 'Dijeda', 'pause tunda', RING, a(p('M10 9v6M14 9v6'))),
        icon('offline', 'Offline', 'terputus tanpa jaringan', CLOUD, a(p('M4 4l16 16'))),
        icon('notification', 'Notifikasi', 'bell lonceng', p('M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM12 5V3'), a(p('M10 20.5h4'))),
        icon('strike', 'Strike', 'api fire flame streak beruntun panas hot', FLAT_STRIKE),
      ],
    },
    {
      id: 'umum',
      name: 'Umum',
      icons: [
        icon('home', 'Beranda', 'home rumah beranda awal dashboard utama', p('M3.5 11L12 4l8.5 7M5.5 9.5V18a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V9.5'), a(p('M10 20v-4.5a2 2 0 0 1 4 0V20'))),
        icon('search', 'Cari','search find', c(10.5, 10.5, 7), a(p('M15.5 15.5l5 5'))),
        icon('settings', 'Pengaturan', 'settings slider preferensi', p('M3.5 7h9M17.5 7h3M3.5 17h3M11.5 17h9'), a(c(15, 7, 2.5)), a(c(9, 17, 2.5))),
        icon('display-settings', 'Pengaturan tampilan', 'tampilan appearance display tema kontras monitor layar', r(3.5, 3.5, 17, 12.5, 2.5), p('M12 16v4.5M8.5 20.5h7'), a(c(12, 9.75, 3.25)), a('<path data-dot d="M12 6.5a3.25 3.25 0 0 1 0 6.5z"/>')),
        icon('add', 'Tambah', 'plus baru', p('M12 4.5v15M4.5 12h15')),
        icon('close', 'Tutup', 'close x batal', p('M6 6l12 12M18 6L6 18')),
        icon('check', 'Centang', 'check selesai ok', p('M4.5 12.5l5 5 10-11')),
        icon('more', 'Lainnya', 'more menu titik', dot(5.5, 12, 1.1), dot(12, 12, 1.1), dot(18.5, 12, 1.1)),
        icon('chevron-right', 'Panah kanan', 'chevron buka lanjut', p('M9.5 5.5L16 12l-6.5 6.5')),
        icon('chevron-down', 'Panah bawah', 'chevron dropdown', p('M5.5 9.5L12 16l6.5-6.5')),
        icon('edit', 'Ubah', 'edit pensil rename', p('M4.5 19.5l1-4.5L16 4.5a1.8 1.8 0 0 1 2.5 0l1 1a1.8 1.8 0 0 1 0 2.5L9 18.5z'), a(p('M14 6.5l3.5 3.5'))),
        icon('copy', 'Salin', 'copy duplikat', r(8.5, 8.5, 12, 12, 2.5), p('M15.5 8.5V6A2.5 2.5 0 0 0 13 3.5H6A2.5 2.5 0 0 0 3.5 6v7A2.5 2.5 0 0 0 6 15.5h2.5')),
        icon('paste', 'Tempel', 'paste clipboard', p('M8.5 5.5h-1a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-11a2 2 0 0 0-2-2h-1'), r(8.5, 3.5, 7, 4, 1.25), a(p('M12 11v6M9.5 14.5L12 17l2.5-2.5'))),
        icon('delete', 'Hapus', 'trash sampah buang', p('M4 6.5h16M9 6.5V5a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 5v1.5M6 6.5l.8 12.1a2 2 0 0 0 2 1.9h6.4a2 2 0 0 0 2-1.9L18 6.5'), a(p('M10 10.5v6M14 10.5v6'))),
        icon('refresh', 'Muat ulang', 'refresh reload', p('M19.42 9A8 8 0 1 0 19.98 12.5'), a(p('M19.5 4.5V9H15'))),
        icon('run', 'Jalankan', 'play run mulai', p('M7.5 5.2v13.6a1 1 0 0 0 1.5.86l11-6.8a1 1 0 0 0 0-1.72L9 4.34a1 1 0 0 0-1.5.86z')),
        icon('stop', 'Hentikan', 'stop kill berhenti', r(5.5, 5.5, 13, 13, 2.5)),
        // Tombol daya: on = simbol daya utuh; off = simbol daya dicoret (busur dan batang diputus di sekitar coretan).
        icon('enable', 'Aktifkan', 'enable aktif aktifkan nyala on power daya tombol power-on', a(p('M7.18 7.25A7.5 7.5 0 1 0 16.82 7.25')), a(p('M12 3.5v8'))),
        icon('disable', 'Nonaktifkan', 'disable nonaktif nonaktifkan mati off power daya tombol power-off', p('M5.86 8.7A7.5 7.5 0 0 0 16.19 19.22M18.9 15.93A7.5 7.5 0 0 0 16.82 7.25'), p('M12 3.5v5'), a(p('M3.5 3.5l17 17'))),
        icon('filter', 'Saring', 'filter', p('M3.5 6.5h17M7 12h10M10.5 17.5h3')),
        icon('sort', 'Urutkan', 'sort order urutan urutkan naik turun', p('M7.5 19.5v-15M4 8l3.5-3.5L11 8'), a(p('M16.5 4.5v15M13 16l3.5 3.5L20 16'))),
        icon('favorite', 'Favorit', 'star bintang', p('M12 3.5l2.47 5.6 6.09.62L15.99 13.8l1.3 5.98L12 16.7l-5.29 3.08 1.3-5.98-4.57-4.08 6.09-.62z')),
        icon('tag', 'Label', 'tag grup kategori', p('M3.5 5.5v6.2a2 2 0 0 0 .6 1.4l6.8 6.8a2 2 0 0 0 2.8 0l6.2-6.2a2 2 0 0 0 0-2.8l-6.8-6.8a2 2 0 0 0-1.4-.6H5.5a2 2 0 0 0-2 2z'), a(dot(8, 8, 1.1))),
        icon('sidebar', 'Bilah samping', 'sidebar panel', WINDOW, p('M9.5 4.5v15'), a(p('M6 8.5h1M6 11.5h1'))),
        icon('keyboard', 'Pintasan', 'keyboard shortcut tombol', r(2.5, 6.5, 19, 11, 2.5), dot(6.5, 10.25), dot(10.17, 10.25), dot(13.83, 10.25), dot(17.5, 10.25), a(p('M8 14h8'))),
        icon('theme', 'Tema', 'dark mode gelap terang bulan', p('M20 14.2A8.5 8.5 0 1 1 9.8 4a7.5 7.5 0 0 0 10.2 10.2z')),
        icon('show', 'Tampilkan', 'eye lihat', EYE, a(c(12, 12, 3))),
        icon('hide', 'Sembunyikan', 'eye off tutup', EYE, c(12, 12, 3), a(p('M4 4l16 16'))),
        icon('maximize', 'Perbesar', 'fullscreen layar penuh', p('M14.5 4.5h5v5M9.5 19.5h-5v-5M19.5 4.5l-6 6M4.5 19.5l6-6')),
        icon('open-external', 'Buka di luar', 'external link jendela', p('M11 4.5H6.5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V13'), a(p('M14.5 3.5h6v6M20.5 3.5l-9 9'))),
        icon('import', 'Impor', 'import impor masuk muat load buka berkas', p('M14.5 4.5H18a2.5 2.5 0 0 1 2.5 2.5v10a2.5 2.5 0 0 1-2.5 2.5h-3.5'), a(p('M3.5 12h11M11 8.5l3.5 3.5-3.5 3.5'))),
        icon('export', 'Ekspor', 'export ekspor keluar simpan save', p('M9.5 4.5H6A2.5 2.5 0 0 0 3.5 7v10A2.5 2.5 0 0 0 6 19.5h3.5'), a(p('M9.5 12h11M17 8.5l3.5 3.5-3.5 3.5'))),
      ],
    },
    {
      id: 'os',
      name: 'Sistem operasi',
      icons: [
        icon('os-linux', 'Linux', 'linux tux os sistem operasi penguin', p(LOGO.tux), p(LOGO.tuxBelly), dot(10.5, 7.5, 0.7), dot(13.5, 7.5, 0.7), a(p('M10.5 9.75L12 10.75l1.5-1M7 20.5h3.5M13.5 20.5H17'))),
        icon('os-ubuntu', 'Ubuntu', 'ubuntu linux os canonical', c(12, 12, 5.5), ...UBUNTU_DOTS.map(([x, y]) => a(c(x, y, 2)))),
        icon('os-debian', 'Debian', 'debian linux os', a(p(LOGO.debian))),
        icon('os-redhat', 'Red Hat / Fedora', 'redhat red hat rhel fedora centos rocky alma linux os', p(LOGO.hatCrown), p(LOGO.hatBrim), a(p('M7 11.5c3 1 7 1 10 0'))),
        icon('os-arch', 'Arch Linux', 'arch linux os manjaro', p(LOGO.arch)),
        icon('os-alpine', 'Alpine', 'alpine linux os container', p(LOGO.hexagon), a(p(LOGO.mountains))),
        icon('os-freebsd', 'FreeBSD', 'freebsd bsd unix os', c(12, 13, 7), a(p(LOGO.horns))),
        icon('os-opensuse', 'openSUSE', 'opensuse suse sles linux os', p(LOGO.gecko), a(dot(16.5, 11, 1.1))),
        icon('os-windows', 'Windows', 'windows microsoft os', ...WINDOWS_PANES.map(([x, y]) => r(x, y, 7.75, 7.75, 1))),
        icon('os-macos', 'macOS', 'macos mac apple os darwin', p(LOGO.apple), a(p(LOGO.appleLeaf))),
        icon('os-raspberry-pi', 'Raspberry Pi', 'raspberry pi raspbian raspios linux os', p(LOGO.berry), ...BERRY_SEEDS.map(([x, y]) => dot(x, y, 0.8)), a(p(LOGO.berryLeaves))),
        icon('os-docker', 'Docker', 'docker container kontainer os', p(LOGO.whale), ...DOCKER_BOXES.map(([x, y]) => a(r(x, y, 3, 3, 0.5)))),
        icon('os-routeros', 'RouterOS (MikroTik)', 'routeros mikrotik winbox router os jaringan', r(3, 12.5, 18, 7, 2), p('M7 12.5V6.5M17 12.5V6.5'), a(dot(7, 16, 1)), a(dot(10, 16, 1)), a(p('M13.5 16h4'))),
      ],
    },
  ],
};
