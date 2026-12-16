// Salinan dari prototyper termul-icon-pack (packs/termul-flat.js). Ubah di sana dulu, lalu salin ulang.
// Termul Flat: bidang warna solid tanpa garis tepi, gradasi, atau bayangan. Grid 24, area gambar 2 sampai 22.
// Nama, label, dan kelompok ikon diambil dari Termul Line supaya kedua paket bisa saling menggantikan.
//
// Arti warna: slate/mist = terminal dan mesin, amber = folder dan kunci, teal = jaringan dan data masuk,
// pink = data keluar dan bagian aktif, hijau = tambah/berhasil, merah = hapus/gagal.
import line, { FLAME, FLAME_CORE, FIRE, EMBER, LOGO, BERRY_SEEDS, UBUNTU_DOTS, WINDOWS_PANES, DOCKER_BOXES } from './termul-line.js';

const palette = {
  slate: '#6678b0',
  mist: '#9fb0de',
  navy: '#2b3560',
  amber: '#f0a02e',
  ochre: '#cc7a14',
  umber: '#704008',
  teal: '#1fa3a3',
  aqua: '#8fe3dc',
  green: '#2fa866',
  red: '#e04f5f',
  pink: '#e0457b',
  blue: '#3f86e0',
  white: '#ffffff',
  fire: FIRE,
  ember: EMBER,
};

// Nama peran yang tampil di pengatur warna.
const paletteLabels = {
  slate: 'Terminal & host',
  mist: 'Bidang terang',
  navy: 'Detail gelap',
  amber: 'Folder & kunci',
  ochre: 'Sisi folder',
  umber: 'Detail folder',
  teal: 'Jaringan & unduh',
  aqua: 'Lampu & kursor',
  green: 'Tambah & berhasil',
  red: 'Hapus & gagal',
  pink: 'Aktif & unggah',
  blue: 'Cloud & info',
  white: 'Simbol',
  fire: 'Api (strike)',
  ember: 'Inti api',
};

// Bidang: F path, R kotak, C lingkaran. Goresan tebal: S path, O cincin. B = bidang dengan sudut dibulatkan.
const ROUND = 'stroke-linecap="round" stroke-linejoin="round"';
const F = (color, d) => `<path fill="{${color}}" d="${d}"/>`;
const R = (color, x, y, w, h, rx) => `<rect fill="{${color}}" x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}"/>`;
const C = (color, x, y, r) => `<circle fill="{${color}}" cx="${x}" cy="${y}" r="${r}"/>`;
const S = (color, d, w = 2) => `<path stroke="{${color}}" stroke-width="${w}" ${ROUND} d="${d}"/>`;
const O = (color, x, y, r, w) => `<circle stroke="{${color}}" stroke-width="${w}" cx="${x}" cy="${y}" r="${r}"/>`;
const HEX = (hex, d) => `<path fill="${hex}" d="${d}"/>`;
const HC = (hex, x, y, r) => `<circle fill="${hex}" cx="${x}" cy="${y}" r="${r}"/>`;
const B = (color, d, w = 1.5) => `<path fill="{${color}}" stroke="{${color}}" stroke-width="${w}" ${ROUND} d="${d}"/>`;

const PANEL = R('slate', 2, 4, 20, 16, 3);
const WINDOW = PANEL + F('mist', 'M2 8.5V7a3 3 0 0 1 3-3h14a3 3 0 0 1 3 3v1.5z');
const PROMPT = S('white', 'M6 11.5L8.75 14 6 16.5');
const PLUS = C('green', 17.5, 17.5, 5) + S('white', 'M17.5 15v5M15 17.5h5', 1.75);
const RACKS = R('slate', 2, 3.5, 20, 7.75, 2.5) + R('slate', 2, 12.75, 20, 7.75, 2.5) + C('aqua', 6, 7.4, 1.4) + C('aqua', 6, 16.6, 1.4) + S('mist', 'M11 7.4h7');
const FOLDER = F('ochre', 'M2 17.5V6a2.5 2.5 0 0 1 2.5-2.5h4.6a2.5 2.5 0 0 1 1.9.9L12.5 6h7A2.5 2.5 0 0 1 22 8.5v4z')
  + F('amber', 'M2 9h20v9a2.5 2.5 0 0 1-2.5 2.5h-15A2.5 2.5 0 0 1 2 18z');
const FILE = F('mist', 'M6.5 2H14l6 6v11.5a2.5 2.5 0 0 1-2.5 2.5h-11A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z') + F('slate', 'M14 2l6 6h-4a2 2 0 0 1-2-2z');
const LOCK_BODY = R('amber', 4, 10, 16, 11.5, 3) + C('umber', 12, 14.75, 1.6) + S('umber', 'M12 15v2.75', 1.75);
const TRAY = S('slate', 'M3.5 15v2.5a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3V15', 3);
const arch = (color) => F(color, 'M2 20.5V12a10 10 0 0 1 20 0v8.5z') + F('navy', 'M6.5 20.5V12a5.5 5.5 0 0 1 11 0v8.5z');
const cloud = (color) => F(color, 'M7 19.5a5.25 5.25 0 0 1-.9-10.4 6.75 6.75 0 0 1 12.9 1.5A4.6 4.6 0 0 1 18 19.5z');
const disc = (color) => C(color, 12, 12, 10);
const EYE = F('mist', 'M1.5 12C3.8 7.3 7.4 4.75 12 4.75S20.2 7.3 22.5 12c-2.3 4.7-5.9 7.25-10.5 7.25S3.8 16.7 1.5 12z') + C('navy', 12, 12, 4.25) + C('white', 13.4, 10.6, 1.25);
const STAR = 'M12 3.5l2.47 5.6 6.09.62L15.99 13.8l1.3 5.98L12 16.7l-5.29 3.08 1.3-5.98-4.57-4.08 6.09-.62z';

const art = {
  // Terminal
  'terminal': [WINDOW, PROMPT, S('aqua', 'M12 16.5h5')],
  'terminal-integrated': [R('mist', 2, 3, 20, 18, 3), F('slate', 'M2 12h20v6a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3z'), S('navy', 'M6 6.25h6M6 9h9', 1.5), S('white', 'M6 14.5l2 2-2 2', 1.75), S('aqua', 'M11.5 18.5h5', 1.75)],
  'terminal-read': [R('slate', 5, 6, 14, 12, 2.5), S('white', 'M8.5 9.5L11 12l-2.5 2.5'), S('aqua', 'M13.5 14.5h2'), S('pink', 'M2.5 7V5A2.5 2.5 0 0 1 5 2.5h2M17 2.5h2A2.5 2.5 0 0 1 21.5 5v2M21.5 17v2a2.5 2.5 0 0 1-2.5 2.5h-2M7 21.5H5A2.5 2.5 0 0 1 2.5 19v-2')],
  'terminal-new': [WINDOW, PROMPT, PLUS],
  'prompt': [S('slate', 'M5 6l6.5 6L5 18', 3), S('pink', 'M13.5 18.5h6', 3)],
  'tab-new': [F('mist', 'M2 10V7a3 3 0 0 1 3-3h6a2 2 0 0 1 2 2v4z'), F('slate', 'M2 9h17a3 3 0 0 1 3 3v5a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3z'), S('white', 'M12 11.5v6M9 14.5h6')],
  'split-right': [R('slate', 2, 4, 9.25, 16, 2.5), R('pink', 12.75, 4, 9.25, 16, 2.5), S('white', 'M5.5 9.5L8 12l-2.5 2.5M16.25 9.5l2.5 2.5-2.5 2.5')],
  'split-down': [R('slate', 2, 3.5, 20, 7.75, 2.5), R('pink', 2, 12.75, 20, 7.75, 2.5), S('white', 'M6 5.5l1.9 1.9L6 9.3M6 14.75l1.9 1.9-1.9 1.9', 1.75)],
  'split-grid': [R('slate', 2, 3.75, 9.25, 7.5, 2), R('mist', 12.75, 3.75, 9.25, 7.5, 2), R('mist', 2, 12.75, 9.25, 7.5, 2), R('slate', 12.75, 12.75, 9.25, 7.5, 2)],
  'broadcast': [S('mist', 'M10.5 12H18M14 12V7.5a2 2 0 0 1 2-2h2M14 12v4.5a2 2 0 0 0 2 2h2'), S('slate', 'M3 8l4 4-4 4', 2.5), C('pink', 19, 5.5, 2.5), C('pink', 19, 12, 2.5), C('pink', 19, 18.5, 2.5)],
  'snippet': [R('slate', 2.5, 2.5, 19, 19, 4), S('white', 'M9.5 7H9a1.75 1.75 0 0 0-1.75 1.75v1.5A1.75 1.75 0 0 1 5.5 12a1.75 1.75 0 0 1 1.75 1.75v1.5A1.75 1.75 0 0 0 9 17h.5M14.5 7h.5a1.75 1.75 0 0 1 1.75 1.75v1.5A1.75 1.75 0 0 0 18.5 12a1.75 1.75 0 0 0-1.75 1.75v1.5A1.75 1.75 0 0 1 15 17h-.5', 1.75), C('aqua', 12, 12, 1.6)],
  'history': [C('mist', 12, 12, 6), S('slate', 'M3.94 8A9 9 0 1 1 3.01 12.5M3.5 3.5V8H8', 2.25), S('navy', 'M12 9v3.25l2 1.25', 1.75)],
  'clear': [F('pink', 'M8.5 19.5l-4.3-4.3a1.7 1.7 0 0 1 0-2.4l8.6-8.6a1.7 1.7 0 0 1 2.4 0l4.6 4.6a1.7 1.7 0 0 1 0 2.4l-8.3 8.3z'), F('mist', 'M8.5 8.5l7 7-4 4h-3l-4.3-4.3a1.7 1.7 0 0 1 0-2.4z'), S('slate', 'M8.5 20.5h12')],

  // Koneksi SSH
  'ssh': [WINDOW, PROMPT, S('ochre', 'M15.25 15.5v-2a2.5 2.5 0 0 1 5 0v2', 1.75), R('amber', 13, 15, 9.5, 7, 1.75), C('umber', 17.75, 18.5, 1.25)],
  'host': [RACKS, S('mist', 'M11 16.6h7')],
  'host-add': [RACKS, PLUS],
  'connect': [S('amber', 'M9 9.5h6M9 14.5h6'), S('slate', 'M1.75 12H5'), S('teal', 'M22.25 12H19'), F('slate', 'M10 5.5H9a5 5 0 0 0-5 5v3a5 5 0 0 0 5 5h1z'), F('teal', 'M14 5.5h1a5 5 0 0 1 5 5v3a5 5 0 0 1-5 5h-1z')],
  'disconnect': [S('amber', 'M7.5 9.5h3.25M7.5 14.5h3.25'), F('slate', 'M8.5 5.5h-1a5 5 0 0 0-5 5v3a5 5 0 0 0 5 5h1z'), F('mist', 'M15.5 5.5h1a5 5 0 0 1 5 5v3a5 5 0 0 1-5 5h-1z'), S('red', 'M13.25 2.5l-1 2.75M11.75 18.75l-1 2.75')],
  'reconnect': [S('teal', 'M4.14 10.5A8 8 0 0 1 18.93 8M19.5 3.5V8H15', 2.5), S('slate', 'M19.86 13.5A8 8 0 0 1 5.07 16M4.5 20.5V16H9', 2.5), C('pink', 12, 12, 2.5)],
  'session-live': [S('teal', 'M8.5 8.5a4.95 4.95 0 0 0 0 7M15.5 8.5a4.95 4.95 0 0 1 0 7', 2.25), S('mist', 'M5.3 5.3a9.5 9.5 0 0 0 0 13.4M18.7 5.3a9.5 9.5 0 0 1 0 13.4', 2.25), C('green', 12, 12, 2.5)],
  'jump-host': [S('mist', 'M4.5 11.5V10a3.75 3.75 0 0 1 7.5 0v1.5M12 10a3.75 3.75 0 0 1 7.5 0v1.5M17.25 9.5l2.25 2.25 2.25-2.25'), C('slate', 4.5, 17.5, 3), C('pink', 12, 17.5, 3), C('slate', 19.5, 17.5, 3)],
  'key': [S('ochre', 'M11.5 12.5L20 4M16.5 7.5l3 3M13.25 10.75l2 2', 2.5), O('amber', 8, 16, 4.25, 3.5)],
  'fingerprint': [R('teal', 2.5, 2.5, 19, 19, 5), `<g transform="translate(3.6 3.6) scale(.7)">${S('white', 'M6 18.5c.9-2 1.25-4 1.25-6.5a4.75 4.75 0 0 1 9.5 0c0 2.8-.3 5.4-1.1 8M3.9 14.5c.2-.8.35-1.6.35-2.5a7.75 7.75 0 0 1 13-5.75M19.2 9.2c.4.9.55 1.8.55 2.8 0 2-.1 3.9-.5 5.75M12 11.75c0 3.4-.6 6.3-1.9 9', 1.9)}</g>`],
  'password': [R('slate', 1.5, 6.5, 21, 11, 3), C('white', 6, 12, 1.4), C('white', 10, 12, 1.4), C('white', 14, 12, 1.4), S('amber', 'M18.25 9.75v4.5')],
  'lock': [S('ochre', 'M8 11V7.5a4 4 0 0 1 8 0V11', 2.5), LOCK_BODY],
  'unlock': [S('ochre', 'M8 11V7a4 4 0 0 1 7.75-1.4', 2.5), LOCK_BODY],
  'trusted': [F('teal', 'M12 2l8.5 3v6.5c0 5-3.4 8.6-8.5 10.5-5.1-1.9-8.5-5.5-8.5-10.5V5z'), S('white', 'M8 12l3 3 5-5.5', 2.25)],
  'latency': [R('slate', 2, 4, 20, 16, 3.5), S('aqua', 'M5 12h3l2-4.5 3.5 9 2-4.5h1', 1.75), C('amber', 18.75, 12, 1.5)],
  'user': [C('amber', 12, 7, 4.75), F('slate', 'M3 21.5c0-5 3.8-8 9-8s9 3 9 8z')],

  // SFTP & file
  'sftp': [FOLDER, S('umber', 'M7 17.5v-5.75L4.75 14M11 11.75v5.75l2.25-2.25', 1.75), S('navy', 'M15.25 15.5v-2a2.5 2.5 0 0 1 5 0v2', 1.75), R('navy', 13, 15, 9.5, 7, 1.75), C('white', 17.75, 18.5, 1.25)],
  'ftp': [FOLDER, S('umber', 'M9.5 17.5v-5.75L7.25 14M14.5 11.75v5.75l2.25-2.25', 1.75)],
  'folder': [FOLDER],
  'folder-open': [F('ochre', 'M2 18V6a2.5 2.5 0 0 1 2.5-2.5h4.1a2.5 2.5 0 0 1 1.9.9L12 6h5a2.5 2.5 0 0 1 2.5 2.5V18z'), F('amber', 'M4.4 11.2a2.5 2.5 0 0 1 2.4-1.7h14a1.75 1.75 0 0 1 1.66 2.3l-2.3 7a2.5 2.5 0 0 1-2.38 1.7H4.3A2.3 2.3 0 0 1 2.1 17.5z')],
  'folder-remote': [FOLDER, S('umber', 'M8.5 14.75h7', 1.75), C('umber', 8, 14.75, 2), C('umber', 16, 14.75, 2)],
  'folder-add': [FOLDER, PLUS],
  'folder-up': [FOLDER, S('umber', 'M12 17.75v-6M9.25 14.5L12 11.75l2.75 2.75')],
  'file': [FILE],
  'file-text': [FILE, S('navy', 'M8 12.5h8M8 16.5h5')],
  'file-code': [FILE, S('navy', 'M10 11.75l-2.5 2.75 2.5 2.75M14 11.75l2.5 2.75-2.5 2.75')],
  'file-key': [FILE, O('navy', 9.75, 16.25, 1.9, 1.75), S('navy', 'M11.25 14.75l4-4M13.75 12.25l1.5 1.5', 1.75)],
  'symlink': [FILE, S('navy', 'M8 18v-1.5a2.5 2.5 0 0 1 2.5-2.5H16M13.25 11.25L16 14l-2.75 2.75')],
  'upload': [TRAY, F('pink', 'M12 2l6 6.75h-3.75V16h-4.5V8.75H6z')],
  'download': [TRAY, F('teal', 'M12 16.5L6 9.75h3.75V2.5h4.5v7.25H18z')],
  'transfer': [F('pink', 'M15 2.75l7 4.75-7 4.75v-3H2.5v-3.5H15z'), F('teal', 'M9 11.75L2 16.5l7 4.75v-3h12.5v-3.5H9z')],
  'transfer-queue': [R('mist', 9, 4.5, 13, 3.5, 1.75), R('teal', 9, 4.5, 8, 3.5, 1.75), R('mist', 9, 10.25, 13, 3.5, 1.75), R('mist', 9, 16, 13, 3.5, 1.75), S('teal', 'M4.5 3.5v5.25M2.5 6.75l2 2 2-2'), C('slate', 4.5, 12.25, 1.5), C('slate', 4.5, 17.75, 1.5)],
  'permissions': [R('slate', 2.5, 2.5, 19, 19, 4), ...[7.25, 12, 16.75].flatMap((y, row) => [7.25, 12, 16.75].map((x, col) => C(row > 0 && col === 1 ? 'navy' : 'aqua', x, y, 1.6)))],
  'disk': [F('mist', 'M5.6 5.5A2.5 2.5 0 0 1 8 3.75h8a2.5 2.5 0 0 1 2.4 1.75L22 15H2z'), R('slate', 2, 13, 20, 7.5, 2.5), S('mist', 'M6 16.75h5', 1.75), C('aqua', 17.5, 16.75, 1.4)],

  // Tunnel & jaringan
  'tunnel': [arch('teal'), S('amber', 'M12 18.5V12M9.5 14.25L12 11.75l2.5 2.5')],
  'tunnel-closed': [arch('mist'), S('red', 'M9.75 12.5l4.5 4.5M14.25 12.5l-4.5 4.5', 2.25)],
  'forward-local': [R('mist', 7, 4, 10, 16, 3), C('slate', 4, 12, 2.75), F('pink', 'M15.5 6.5l7 5.5-7 5.5V14h-7v-4h7z')],
  'forward-remote': [R('mist', 7, 4, 10, 16, 3), C('slate', 20, 12, 2.75), F('teal', 'M8.5 6.5l-7 5.5 7 5.5V14h7v-4h-7z')],
  'forward-dynamic': [S('mist', 'M6 12h5c3.5 0 3-6 6.5-6h.5M11 12h7M11 12c3.5 0 3 6 6.5 6h.5'), C('slate', 4.5, 12, 3), F('pink', 'M17.5 3l5 3-5 3z'), F('amber', 'M17.5 9l5 3-5 3z'), F('teal', 'M17.5 15l5 3-5 3z')],
  'port': [R('slate', 2.5, 2.5, 19, 19, 4), F('navy', 'M6 17.5v-7h3v-3h6v3h3v7z'), S('amber', 'M9 16.25V14.5M12 16.25V14.5M15 16.25V14.5', 1.5)],
  'proxy': [S('mist', 'M2.5 12H18', 2.5), F('slate', 'M17 7.5l5.5 4.5-5.5 4.5z'), R('pink', 6, 7, 9, 10, 2.5), C('white', 10.5, 12, 1.75)],
  'route': [S('mist', 'M6 18.5h8.5a3.25 3.25 0 0 0 0-6.5h-5a3.25 3.25 0 0 1 0-6.5H18', 2.5), C('slate', 5, 18.5, 3.25), C('pink', 19, 5.5, 3.25)],
  'network': [S('mist', 'M12 6v6M5 18v-3a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v3'), R('pink', 8.5, 2, 7, 6.5, 2), R('slate', 1.5, 15.5, 7, 6.5, 2), R('slate', 15.5, 15.5, 7, 6.5, 2)],
  'localhost': [R('slate', 3.5, 4, 17, 12.5, 2.5), R('mist', 1.5, 17.5, 21, 3, 1.5), S('white', 'M10.5 7.5l3 2.75-3 2.75')],
  'internet': [disc('blue'), S('white', 'M2.75 12h18.5M12 2.75c2.7 2.6 4 5.7 4 9.25s-1.3 6.65-4 9.25c-2.7-2.6-4-5.7-4-9.25s1.3-6.65 4-9.25z', 1.5)],
  'cloud': [cloud('blue')],
  'firewall': [R('red', 2, 3.5, 9.5, 5, 1.25), R('ochre', 12.5, 3.5, 9.5, 5, 1.25), R('ochre', 2, 9.5, 5, 5, 1.25), R('red', 8, 9.5, 8, 5, 1.25), R('ochre', 17, 9.5, 5, 5, 1.25), R('red', 2, 15.5, 9.5, 5, 1.25), R('ochre', 12.5, 15.5, 9.5, 5, 1.25)],
  'bandwidth': [R('mist', 2.5, 15, 4, 6, 1.25), R('mist', 7.5, 11.5, 4, 9.5, 1.25), R('slate', 12.5, 7.5, 4, 13.5, 1.25), R('pink', 17.5, 3, 4, 18, 1.25)],

  // Status
  'success': [disc('green'), S('white', 'M7.5 12.5l3 3 6-6.5', 2.25)],
  'error': [disc('red'), S('white', 'M8.5 8.5l7 7M15.5 8.5l-7 7', 2.25)],
  'warning': [F('amber', 'M9.6 3.9L1.8 17.4a2.75 2.75 0 0 0 2.4 4.1h15.6a2.75 2.75 0 0 0 2.4-4.1L14.4 3.9a2.75 2.75 0 0 0-4.8 0z'), S('umber', 'M12 9v5', 2.25), C('umber', 12, 17.75, 1.35)],
  'info': [disc('blue'), S('white', 'M12 11.5v5', 2.25), C('white', 12, 7.5, 1.4)],
  'loading': [O('mist', 12, 12, 8.5, 3), S('pink', 'M12 3.5a8.5 8.5 0 0 1 8.5 8.5', 3)],
  'paused': [disc('amber'), S('umber', 'M9.5 8.75v6.5M14.5 8.75v6.5', 2.5)],
  'offline': [cloud('mist'), S('red', 'M4 3.5l16.5 17', 2.5)],
  'notification': [F('ochre', 'M8.5 18.5h7a3.5 3.5 0 0 1-7 0z'), F('amber', 'M12 2.5a7 7 0 0 1 7 7v5l2 2.6a1 1 0 0 1-.8 1.6H3.8a1 1 0 0 1-.8-1.6l2-2.6v-5a7 7 0 0 1 7-7z'), C('red', 18, 5.5, 3.25)],
  'strike': [B('fire', FLAME), F('ember', FLAME_CORE)],

  // Umum
  'home': [F('slate', 'M5 10.5l7-6 7 6V19a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z'), F('mist', 'M10 21v-4a2 2 0 0 1 4 0v4z'), S('pink', 'M2.5 11.5L12 3.5l9.5 8', 2.75)],
  'search': [S('slate', 'M16 16l5 5', 3.25), C('mist', 10.5, 10.5, 6.75), O('slate', 10.5, 10.5, 6.75, 2.5)],
  'settings': [S('mist', 'M3 7h18M3 17h18', 2.75), C('slate', 15.5, 7, 3.5), C('pink', 8.5, 17, 3.5)],
  'display-settings': [R('slate', 2, 3, 20, 14, 3), S('mist', 'M12 17v3.5M8 20.5h8', 2.25), C('white', 12, 10, 4), F('navy', 'M12 6a4 4 0 0 1 0 8z')],
  'add': [S('green', 'M12 4.5v15M4.5 12h15', 3.5)],
  'close': [S('slate', 'M6 6l12 12M18 6L6 18', 3.25)],
  'check': [S('green', 'M4.5 12.5l5 5 10-11', 3.25)],
  'more': [C('slate', 5, 12, 2.1), C('slate', 12, 12, 2.1), C('slate', 19, 12, 2.1)],
  'chevron-right': [S('slate', 'M9 5.5l6.5 6.5L9 18.5', 3)],
  'chevron-down': [S('slate', 'M5.5 9l6.5 6.5L18.5 9', 3)],
  'edit': [F('amber', 'M4.9 14.6L15 4.5 19.5 9 9.4 19.1z'), F('pink', 'M15 4.5l1.3-1.3a2.2 2.2 0 0 1 3.1 0l1.4 1.4a2.2 2.2 0 0 1 0 3.1L19.5 9z'), F('slate', 'M4.9 14.6l4.5 4.5L3 21z')],
  'copy': [R('mist', 2.5, 2.5, 13.5, 13.5, 3), R('slate', 8, 8, 13.5, 13.5, 3)],
  'paste': [R('slate', 4, 3.5, 16, 18.5, 3), R('amber', 8, 2, 8, 4.75, 1.5), S('white', 'M12 10.5v7M9 14.75l3 3 3-3')],
  'delete': [S('red', 'M9 5V4a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 4v1'), R('red', 3, 4.5, 18, 3.25, 1.5), F('red', 'M5 9h14l-.9 10.7a2.5 2.5 0 0 1-2.5 2.3H8.4a2.5 2.5 0 0 1-2.5-2.3z'), S('white', 'M10 12.5v6M14 12.5v6', 1.75)],
  'refresh': [S('teal', 'M19.42 9A8 8 0 1 0 19.98 12.5M19.5 4V9h-5', 2.75)],
  'run': [F('green', 'M6 4.6v14.8a1.75 1.75 0 0 0 2.65 1.5l12.2-7.4a1.75 1.75 0 0 0 0-3L8.65 3.1A1.75 1.75 0 0 0 6 4.6z')],
  'stop': [R('red', 4.5, 4.5, 15, 15, 3)],
  'enable': [disc('green'), S('white', 'M8.63 8.73A5.25 5.25 0 1 0 15.37 8.73M12 5.75v6', 2.25)],
  // Coretan dibuat "memotong" simbol: goresan lebar warna latar dulu, lalu coretan putih di atasnya.
  'disable': [disc('mist'), S('white', 'M8.63 8.73A5.25 5.25 0 1 0 15.37 8.73M12 5.75v6', 2.25), S('mist', 'M6.5 6.5l11 11', 5), S('white', 'M6.75 6.75l10.5 10.5', 2.25)],
  'filter': [S('slate', 'M3.5 6.5h17', 3), S('mist', 'M7 12h10', 3), S('pink', 'M10.75 17.5h2.5', 3)],
  'sort': [S('slate', 'M7.5 20v-15.5M3.5 8.5l4-4 4 4', 2.75), S('pink', 'M16.5 4v15.5M12.5 15.5l4 4 4-4', 2.75)],
  'favorite': [B('amber', STAR)],
  'tag': [B('pink', 'M3.5 5.5v6.2a2 2 0 0 0 .6 1.4l6.8 6.8a2 2 0 0 0 2.8 0l6.2-6.2a2 2 0 0 0 0-2.8l-6.8-6.8a2 2 0 0 0-1.4-.6H5.5a2 2 0 0 0-2 2z'), C('white', 8, 8, 1.75)],
  'sidebar': [PANEL, F('mist', 'M2 7a3 3 0 0 1 3-3h4.5v16H5a3 3 0 0 1-3-3z'), S('navy', 'M5 8.5h1.75M5 12h1.75', 1.75)],
  'keyboard': [R('slate', 1.5, 5.5, 21, 13, 3), C('white', 6, 9.75, 1.15), C('white', 10, 9.75, 1.15), C('white', 14, 9.75, 1.15), C('white', 18, 9.75, 1.15), S('aqua', 'M8 14.5h8')],
  'theme': [B('amber', 'M20 14.2A8.5 8.5 0 1 1 9.8 4a7.5 7.5 0 0 0 10.2 10.2z')],
  'show': [EYE],
  'hide': [EYE, S('red', 'M4 3.5l16 17', 2.5)],
  'maximize': [S('pink', 'M14 4h6v6M20 4l-6 6', 2.75), S('slate', 'M10 20H4v-6M4 20l6-6', 2.75)],
  'open-external': [S('slate', 'M10.5 4.5H7a3 3 0 0 0-3 3V17a3 3 0 0 0 3 3h9.5a3 3 0 0 0 3-3v-3.5', 2.75), S('pink', 'M14.5 3.5h6v6M20.5 3.5L12 12', 2.75)],
  'import': [S('slate', 'M14.5 4H18a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3h-3.5', 2.75), S('teal', 'M3 12h11.5M10.75 8l4 4-4 4', 2.75)],
  'export': [S('slate', 'M9.5 4H6a3 3 0 0 0-3 3v10a3 3 0 0 0 3 3h3.5', 2.75), S('pink', 'M9.5 12H21M17 8l4 4-4 4', 2.75)],

  // Sistem operasi: warna khas tiap merek ditulis langsung (tidak ikut palet).
  'os-linux': [HEX('#3a3f4b', LOGO.tux), HEX('#ffffff', LOGO.tuxBelly + 'z'), HC('#ffffff', 10.5, 7.5, 1.1), HC('#ffffff', 13.5, 7.5, 1.1), HC('#1b1d26', 10.7, 7.6, 0.5), HC('#1b1d26', 13.3, 7.6, 0.5), HEX('#f5b62e', 'M10.25 9.5h3.5L12 11z'), `<rect fill="#f5b62e" x="6" y="18.5" width="5" height="2.5" rx="1.25"/><rect fill="#f5b62e" x="13" y="18.5" width="5" height="2.5" rx="1.25"/>`],
  'os-ubuntu': [HC('#e95420', 12, 12, 10), `<circle stroke="#ffffff" stroke-width="2" cx="12" cy="12" r="5.5"/>`, ...UBUNTU_DOTS.map(([x, y]) => HC('#e95420', x, y, 2.8) + HC('#ffffff', x, y, 1.8))],
  'os-debian': [`<path stroke="#d70a53" stroke-width="2.5" stroke-linecap="round" d="${LOGO.debian}"/>`],
  'os-redhat': [HEX('#ee0000', LOGO.hatCrown), HEX('#ee0000', LOGO.hatBrim)],
  'os-arch': [HEX('#1793d1', LOGO.arch)],
  'os-alpine': [HEX('#0d597f', LOGO.hexagon), HEX('#ffffff', LOGO.mountains)],
  'os-freebsd': [`<path fill="#ab2b28" stroke="#ab2b28" stroke-width="1.5" stroke-linejoin="round" d="${LOGO.horns.replace(/M18/, 'zM18')}z"/>`, HC('#ab2b28', 12, 13, 7.5), `<path stroke="#ffffff" stroke-width="1.5" stroke-linecap="round" d="M8 11a4.5 4.5 0 0 1 3-2.5"/>`],
  'os-opensuse': [HEX('#73ba25', LOGO.gecko), HC('#ffffff', 16.5, 11, 1.8), HC('#1b1d26', 16.7, 11, 0.8)],
  'os-windows': WINDOWS_PANES.map(([x, y]) => `<rect fill="#0078d4" x="${x}" y="${y}" width="7.75" height="7.75" rx="1"/>`),
  'os-macos': [HEX('#a6adbb', LOGO.apple), HEX('#a6adbb', LOGO.appleLeaf)],
  'os-raspberry-pi': [HEX('#3fae49', LOGO.berryLeaves), HEX('#c51a4a', LOGO.berry), ...BERRY_SEEDS.map(([x, y]) => HC('#ffffff', x, y, 0.8))],
  'os-docker': [HEX('#2496ed', LOGO.whale), ...DOCKER_BOXES.map(([x, y]) => `<rect fill="#2496ed" x="${x}" y="${y}" width="3" height="3" rx="0.5"/>`), HC('#ffffff', 17.5, 14, 0.8)],
  'os-routeros': [R('slate', 3, 12.5, 18, 7, 2), S('mist', 'M7 12.5V6.5M17 12.5V6.5', 2), C('green', 7, 16, 1.2), C('aqua', 10, 16, 1.2), S('mist', 'M13.5 16h4', 2)],
};

export default {
  id: 'termul-flat',
  name: 'Termul Flat',
  description: 'Bidang warna solid tanpa garis tepi, terbaca di tema terang dan gelap.',
  prefix: 'termul-flat',
  grid: 24,
  mode: 'flat',
  palette,
  paletteLabels,
  groups: line.groups.map((group) => ({
    ...group,
    icons: group.icons.filter((i) => art[i.name]).map((i) => ({ ...i, body: art[i.name].join('') })),
  })),
};
