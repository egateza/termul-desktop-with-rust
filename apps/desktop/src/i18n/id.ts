import type { Host, HostInput, ImportReport, ImportResult, SecretKind, VaultImport } from "../ipc";

const AUTH: Record<Host["authMethod"], string> = {
  AGENT: "Key di ~/.ssh, lalu password",
  KEY: "File private key",
  PASSWORD: "Password",
};

const ENVIRONMENT: Record<HostInput["environment"], string> = {
  NONE: "Tidak ditentukan",
  DEV: "Development",
  STAGING: "Staging",
  PROD: "Produksi",
};

const SECRET: Record<SecretKind, string> = {
  login: "Login",
  passphrase: "Passphrase key",
  sudo: "sudo",
  root: "root",
};

const VAULT_IMPORT: Record<VaultImport, string> = {
  missing: "Versi Java tidak punya vault, jadi tidak ada password yang diimpor.",
  imported: "Vault password ikut diimpor; master password-nya sama dengan versi Java.",
  unchanged: "Vault password sudah sama dengan versi Java.",
  kept: "Vault password tidak diganti.",
};

/** Host yang tidak ditambahkan, beserta alasannya. */
function notAdded({ existing, skipped }: ImportReport): string[] {
  const names = skipped.map(({ name, reason }) => `${name} (${reason})`);
  return [
    ...(existing > 0 ? [`${existing} host sudah ada dan tidak diubah`] : []),
    ...(names.length > 0 ? [`dilewati: ${names.join(", ")}`] : []),
  ];
}

/** Bahasa acuan. Teks yang berisi nilai ditulis sebagai fungsi, supaya jamak dan urutan kata bebas per bahasa. */
export const id = {
  /** Untuk format tanggal dan angka. */
  locale: "id-ID",

  common: {
    cancel: "Batal",
    close: "Tutup",
    save: "Simpan",
    edit: "Edit",
    delete: "Hapus",
    add: "Tambah",
    done: "Selesai",
    ungrouped: "Tanpa grup",
  },

  app: {
    pickHost: "Pilih host di kiri untuk menyambung.",
    closeTab: (name: string) => `Tutup ${name}`,
    themeCopied: (path: string) => `Edit tema ini di ${path}`,
    minimize: "Minimize",
    maximize: "Maximize",
    restore: "Restore",
  },

  shortcuts: {
    hint: "Klik sebuah shortcut, lalu tekan kombinasi barunya. Esc membatalkan, Backspace mematikannya.",
    global: "Di mana saja",
    terminal: "Saat terminal aktif",
    recording: "Tekan kombinasi…",
    none: "Tidak ada",
    change: (action: string) => `Ganti shortcut ${action}`,
    reset: (combo: string) => `Kembalikan ke ${combo}`,
    problems: {
      reserved: (combo: string) => `${combo} dipakai untuk menempel atau menyalin, jadi tidak bisa dipakai.`,
      needsModifier: "Pakai Ctrl atau Alt, atau tombol F1–F12, supaya tidak menghalangi mengetik di terminal.",
      taken: (combo: string, other: string) => `${combo} sudah dipakai untuk "${other}".`,
    },
    actions: {
      openManager: "Buka Kelola host",
      openSettings: "Buka Pengaturan",
      toggleFiles: "Buka atau tutup panel file",
      fontBigger: "Perbesar font terminal",
      fontSmaller: "Perkecil font terminal",
      fontReset: "Kembalikan ukuran font terminal",
      injectSudo: "Kirim password sudo",
      injectRoot: "Kirim password root",
      terminalSearch: "Cari di terminal",
      copy: "Salin teks yang dipilih",
    },
  },

  export: {
    button: "Ekspor",
    tip: "Simpan daftar host ke file .json (Ctrl+E). Password tidak ikut",
    title: "Ekspor host",
    scope: "Host yang diekspor",
    all: "Semua host",
    shown: "Yang tampil di daftar",
    picked: "Yang dipilih",
    count: (count: number) => `${count} host`,
    preview: "Isi file",
    hint: "Tanpa password. Bisa diimpor oleh TermUL versi ini maupun versi Java.",
    copy: "Salin",
    save: "Simpan…",
    copied: (count: number) => `${count} host disalin sebagai JSON.`,
    saved: (count: number, path: string) => `${count} host diekspor ke ${path}`,
  },

  import: {
    button: "Impor",
    tip: "Dari TermUL versi Java di PC ini, atau dari file profil (.json)",
    title: "Impor host",
    javaFound: "TermUL versi Java ditemukan di PC ini. Pilih sumber impornya.",
    options: {
      java: {
        title: "TermUL versi Java",
        detail: "Semua host, host key, dan vault password dari versi Java di PC ini. Data versi Java tidak diubah.",
      },
      file: {
        title: "File profil (.json)",
        detail: "File ekspor TermUL atau profiles.json. Hanya daftar host; password tidak ikut.",
      },
    },
    fileResult: (hosts: ImportReport) =>
      `Impor selesai. ${[`${hosts.added} host ditambahkan`, ...notAdded(hosts)].join("; ")}.`,
    javaResult: ({ hosts, keysAdded, keysSkipped }: ImportResult, vault: VaultImport) => {
      const parts = [`${hosts.added} host dan ${keysAdded} host key ditambahkan`, ...notAdded(hosts)];
      if (keysSkipped > 0) {
        parts.push(`${keysSkipped} host key dilewati karena host-nya sudah dikenal dengan key lain`);
      }
      return `Impor selesai. ${parts.join("; ")}. ${VAULT_IMPORT[vault]}`;
    },
  },

  panel: {
    search: "Cari host",
    editHost: (name: string) => `Edit ${name}`,
    noMatch: "Tidak ada host yang cocok.",
    empty: "Belum ada host.",
    manage: "Kelola host",
    settings: "Pengaturan",
    log: "Log",
    lockVault: "Kunci vault",
    unlockVault: "Buka vault",
  },

  settings: {
    title: "Pengaturan",
    close: "Tutup (Esc)",
    sections: {
      appearance: "Tampilan",
      terminal: "Terminal",
      shortcuts: "Shortcut",
      security: "Keamanan",
      general: "Umum",
      about: "Tentang",
    },
    saved: "Perubahan langsung dipakai dan disimpan.",
    language: "Bahasa",
    languageHint: "Bahasa menu dan tombol. Pesan dari koneksi dan dialog password masih berbahasa Indonesia.",
    theme: "Tema",
    themeHint: "Warna dan bentuk seluruh aplikasi. Salin tema untuk mengubahnya sendiri.",
    myThemes: "Tema saya",
    builtIn: "Bawaan",
    copyTheme: "Salin tema",
    icons: "Ikon",
    iconsHint: "Gaya ikon di tombol dan menu.",
    backdrop: "Latar",
    backdropHint: "Efek di balik window. Blur, Acrylic, dan Mica membuat desktop di belakangnya terlihat samar.",
    backdrops: { none: "Tanpa blur", blur: "Blur", acrylic: "Acrylic", mica: "Mica" },
    opacity: "Opasitas latar",
    opacityHint: "Seberapa pekat latar terminal. Teksnya tetap penuh.",
    uiFont: "Font window",
    uiFontHint: "Font menu, tombol, dan form.",
    uiFontSample: "Kelola host · Sambungkan · Pengaturan 0123456789",
    uiFontSize: "Ukuran font window",
    followTheme: (font?: string) => (font ? `Ikuti tema (${font})` : "Ikuti tema"),
    font: "Font terminal",
    fontHint: "Hanya font monospace yang terpasang yang ditampilkan.",
    defaultFont: (font: string) => `Bawaan (${font})`,
    fontMissing: (font: string) => `${font} (tidak terpasang)`,
    fontSize: "Ukuran font terminal",
    image: "Gambar latar",
    imageHint: "Tampil di belakang teks terminal, sesuai opasitas latar.",
    imageKinds: { none: "Tanpa gambar", file: "File gambar", wallpaper: "Wallpaper desktop" },
    imageFile: "File gambar",
    imageNone: "Belum dipilih",
    imagePick: "Pilih gambar…",
    imageVisibility: "Kejelasan gambar",
    imageVisibilityHint: "Makin kecil, makin tertutup warna latar tema, supaya teks tetap terbaca.",
    imageBlur: "Blur gambar",
    scrollback: "Baris riwayat",
    scrollbackHint: "Jumlah baris yang bisa digulir ke atas, untuk setiap tab.",
    remember: "Ingat vault di PC ini",
    rememberHint: "Vault terbuka tanpa master password selama memakai akun Windows ini",
    noVault: "Belum ada vault. Vault dibuat saat password pertama disimpan dari form host.",
  },

  updates: {
    version: (version: string) => `TermUL ${version}`,
    check: "Periksa update",
    checking: "Memeriksa…",
    notChecked: "Versi yang sedang dipakai.",
    latest: "Ini versi terbaru.",
    available: (version: string) => `Versi ${version} tersedia.`,
    show: "Lihat update",
    badge: (version: string) => `Update ${version}`,
    auto: "Periksa update otomatis",
    autoHint: "Saat aplikasi dibuka dan setiap 12 jam, lewat GitHub. Tidak ada yang dipasang sendiri.",
    whatsNew: "Yang baru",
    whatsNewHint: "Catatan rilis 10 versi terakhir.",
    showWhatsNew: "Lihat yang baru",
    updated: (version: string) => `TermUL sudah diperbarui ke versi ${version}.`,
    title: (version: string) => `Update ${version} tersedia`,
    running: (version: string) =>
      `Anda memakai versi ${version}. Unduh installer dari halaman rilis, tutup TermUL, lalu jalankan installer-nya.`,
    heading: (version: string) => `Versi ${version}`,
    versions: "Versi",
    inUse: "dipakai",
    test: "Rilis uji",
    noNotes: "Tidak ada catatan untuk versi ini.",
    later: "Nanti",
    openPage: "Buka halaman rilis",
  },

  form: {
    newTitle: "Host baru",
    editTitle: "Edit host",
    name: "Nama",
    group: "Grup",
    groupHint: "mis. Produksi/Backend",
    host: "Alamat host",
    port: "Port",
    username: "Username",
    auth: "Login",
    authMethods: AUTH,
    keyPath: "Lokasi private key",
    jump: "Jump host",
    noJump: "Tanpa jump host",
    environment: "Environment",
    environments: ENVIRONMENT,
    sensitive: "Host sensitif",
    sensitiveAuto: "Ya kalau produksi",
    yes: "Ya",
    no: "Tidak",
    directory: "Folder awal",
    notes: "Catatan (jangan isi password)",
  },

  secrets: {
    title: "Password (disimpan terenkripsi di vault)",
    kinds: SECRET,
    stored: "Tersimpan",
    waiting: "Terisi, menunggu Simpan",
    missing: "Belum ada",
    fill: "Isi",
    replace: "Ganti",
  },

  log: {
    title: "Log aplikasi",
    level: "Level log",
    allLevels: "Semua level",
    problems: "WARN dan ERROR",
    search: "Cari di log",
    openFolder: "Buka folder",
    close: "Tutup log",
    entries: "Catatan log",
    noMatch: "Tidak ada catatan yang cocok.",
    empty: "Belum ada catatan.",
  },

  terminal: {
    connecting: (host: string) => `Menyambung ke ${host}…`,
    reconnect: "Sambung lagi (Enter)",
    search: "Cari di terminal",
    notFound: "Tidak ada",
    previous: "Sebelumnya",
    next: "Berikutnya",
    closeSearch: "Tutup pencarian",
  },

  knownHosts: {
    title: "Known hosts",
    titleFor: (host: string) => `Host key ${host}`,
    hint: "Host key server yang sudah dipercaya. Hapus yang lama kalau sebuah server di-install ulang.",
    manage: "Kelola…",
    button: "Host key",
    tip: "Lihat atau hapus host key yang tersimpan untuk host ini",
    intro: "Server yang key-nya berbeda dari daftar ini ditolak. Setelah dihapus, fingerprint-nya ditanyakan lagi.",
    search: "Cari host atau fingerprint",
    columnHost: "Host",
    columnType: "Tipe key",
    columnFingerprint: "Fingerprint",
    hashed: "(nama di-hash)",
    noMatch: "Tidak ada yang cocok.",
    empty: "Belum ada host key yang tersimpan.",
    emptyFor: (host: string) => `Belum ada host key yang tersimpan untuk ${host}.`,
    remove: (count: number) => (count > 1 ? `Hapus ${count}` : "Hapus"),
    removed: (count: number) => `${count} host key dihapus.`,
    openFolder: "Buka folder",
  },

  files: {
    title: (host: string) => `File di ${host}`,
    toggle: "File di server",
    close: "Tutup panel file",
    resize: "Lebar panel file",
    path: "Folder di server",
    up: "Folder di atasnya (Backspace)",
    home: "Folder home",
    refresh: "Muat ulang (F5)",
    download: "Unduh",
    downloadTip: "Unduh yang dipilih ke folder di PC ini",
    filter: "Saring nama",
    filterTip: "Sebagian nama, atau pola seperti *.log (Ctrl+F)",
    list: "Isi folder",
    columns: { name: "Nama", size: "Ukuran", modified: "Diubah", mode: "Izin" },
    link: "symlink",
    count: (shown: number, total: number) => (shown === total ? `${total} item` : `${shown} dari ${total} item`),
    selected: (count: number) => `${count} dipilih`,
    loading: "Memuat…",
    offline: "Panel file bisa dipakai setelah tab tersambung.",
    empty: "Folder ini kosong.",
    noMatch: "Tidak ada nama yang cocok.",
    truncated: (count: number) => `Isi folder terlalu banyak. Hanya ${count} yang ditampilkan.`,
    retry: "Coba lagi",
    transfers: "Unduhan",
    items: (count: number) => `${count} item`,
    waiting: "Menunggu giliran",
    preparing: "Membaca isi folder…",
    copying: (done: string, total: string) => `${done} dari ${total}`,
    cancel: (name: string) => `Batalkan unduhan ${name}`,
    done: (files: number, size: string, folder: string) => `${files} file (${size}) diunduh ke ${folder}`,
    skipped: (count: number, names: string[]) =>
      `${count} tidak ikut karena bukan file biasa, tidak bisa dibaca, atau namanya tidak bisa dipakai di Windows: ${names.join(", ")}${count > names.length ? ", …" : ""}`,
    failed: (name: string, reason: string) => `Unduhan ${name} gagal. ${reason}`,
  },

  toast: {
    dismiss: "Tutup notifikasi",
    dismissFor: (title: string) => `Tutup notifikasi ${title}`,
    showTab: "Buka tab",
    showLog: "Lihat log",
  },

  paste: {
    title: (host: string) => `Tempel ke ${host}?`,
    body: (lines: number) =>
      `Host ini sensitif. Teksnya berisi ${lines} baris dan bisa langsung dijalankan.`,
    more: (lines: number) => `… (+${lines} baris)`,
    accept: "Tempel",
  },

  manager: {
    title: "Kelola host",
    close: "Tutup (Esc)",
    search: "Cari nama, alamat, atau username (Ctrl+F)",
    count: (shown: number, total: number) =>
      shown === total ? `${total} host` : `${shown} dari ${total} host`,
    newHost: "Host baru",
    sort: "Urutkan",
    sortDone: "Selesai mengurutkan",
    sortHint: (group: string) =>
      `Atur urutan host di ${group} dengan tombol panah, atau Alt+↑ dan Alt+↓. Pilih grup lain di kiri untuk melanjutkan.`,
    moveUp: (name: string) => `Naikkan ${name}`,
    moveDown: (name: string) => `Turunkan ${name}`,
    views: "Tampilan",
    all: "Semua host",
    favorites: "Favorit",
    recent: "Terakhir dipakai",
    groups: "Grup",
    manageGroups: "Kelola grup…",
    list: "Daftar host",
    columnName: "Nama",
    columnAddress: "Alamat",
    columnAuth: "Login",
    badges: { AGENT: "~/.ssh", KEY: "key", PASSWORD: "password" } satisfies typeof AUTH,
    badgeJump: "jump",
    addFavorite: "Tambah ke favorit",
    removeFavorite: "Hapus dari favorit",
    emptyView: "Belum ada host di sini.",
    nothingSelected: "Belum ada host yang dipilih.",
    recentRank: (rank: number | null) =>
      rank === null ? "Tidak baru dipakai" : rank === 1 ? "Paling baru dipakai" : `Terakhir dipakai: urutan ${rank}`,
    connection: "Koneksi",
    noJump: "Tidak ada (langsung)",
    usedBy: "Jump host untuk",
    homeDirectory: "Folder home",
    secrets: "Password di vault",
    noSecrets: "Belum ada",
    secretNames: { login: "login", passphrase: "passphrase", sudo: "sudo", root: "root" } satisfies typeof SECRET,
    sensitiveOn: "Ya, paste dikonfirmasi",
    notes: "Catatan",
    connect: "Connect",
    duplicate: "Duplikat",
    copyName: (name: string, number: number) =>
      number === 1 ? `${name} (salinan)` : `${name} (salinan ${number})`,
    duplicated: "Salinan dibuat. Password tidak ikut disalin.",
    selected: (count: number) => `${count} host dipilih`,
    selectedHint: "Sambungkan membuka satu tab untuk setiap host.",
    connectMany: (count: number) => `Sambungkan ${count} host`,
    moveTo: "Pindahkan ke grup",
    chooseGroup: "Pilih grup…",
    moved: (count: number, group: string) => `${count} host dipindahkan ke ${group}`,
    saved: (name: string) => `${name} disimpan`,
    discardTitle: "Buang isian?",
    discardBody: "Isian di form belum disimpan.",
    discard: "Buang",
    deleteTitle: (names: string[]) =>
      names.length === 1 ? `Hapus ${names[0]}?` : `Hapus ${names.length} host?`,
    deleteBody: "Host dan password-nya di vault dihapus dari komputer ini. Tidak ada yang berubah di server.",
    deleted: (count: number) => `${count} host dihapus`,
    hint: "Ctrl+klik atau Shift+klik untuk memilih beberapa · Enter sambungkan · F2 edit · Del hapus",
  },

  test: {
    button: "Tes",
    tip: "Coba login, lalu langsung tutup koneksinya",
    running: "Mengetes koneksi…",
    works: "Koneksi berhasil",
    notTested: "Login belum dites",
    failed: { connect: "Koneksi gagal", hostKey: "Host key ditolak", login: "Login gagal" },
    connecting: (address: string) => `Menghubungi ${address} dan memeriksa host key`,
    reached: (address: string, millis: number) =>
      `${address} tercapai dalam ${millis} ms, host key cocok dengan known_hosts`,
    loggingIn: (username: string) => `Login sebagai ${username}`,
    closing: "Menutup sesi tes",
    signedIn: (username: string, password: boolean) =>
      `Login sebagai ${username} dengan ${password ? "password" : "key"}`,
    closed: "Sesi tes sudah ditutup",
    sudoNotTested: "Password sudo dan root tidak dites di sini",
    newHostKey: (host: string, fingerprint: string) =>
      `Host key ${host} belum dikenal (${fingerprint}). Kamu akan diminta mencocokkannya saat menyambung pertama kali.`,
    secretMissing: (address: string) =>
      `Password atau passphrase untuk ${address} tidak ada di vault, atau vault tidak dibuka.`,
    hints: {
      connect: "Periksa alamat dan port, atau atur jump host kalau server ini tidak bisa dihubungi langsung.",
      hostKey: "Ini bisa berarti ada yang menyadap koneksi. Cek ke admin server sebelum menyambung.",
      login: "Periksa username, password, atau private key.",
    },
    dismiss: "Tutup hasil tes",
  },

  groups: {
    title: "Kelola grup",
    subtitle: "Urutan di sini dipakai di daftar host.",
    hosts: (count: number) => `${count} host`,
    empty: "Belum ada grup.",
    name: "Nama grup",
    newGroup: "Grup baru",
    rename: (name: string) => `Ganti nama ${name}`,
    renameShort: "Ganti nama",
    remove: (name: string) => `Hapus ${name}`,
    confirmDelete: (name: string, hosts: number) =>
      hosts === 0
        ? `Hapus grup ${name} beserta subgrupnya?`
        : `Hapus grup ${name} beserta subgrupnya? ${hosts} host di dalamnya menjadi tanpa grup.`,
  },
};

export type Messages = typeof id;
