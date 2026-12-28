# Perubahan di luar plan

Perubahan yang termasuk plan dicatat di [PLAN.md](PLAN.md).

## 2026-12-28

- **Tab yang tidak muat dikumpulkan di satu menu** (permintaan user). Bilah tab tidak lagi bergulir ke samping: tab yang
  muat tetap tampil, sisanya ada di tombol berisi jumlahnya di ujung kanan. Tab yang dipilih dari menu langsung tampil
  di bilah, dan tab aktif tidak pernah terkumpul. Urutan tab tidak berubah, jadi Ctrl+Tab dan Ctrl+1 sampai Ctrl+9
  tetap sama. Bilah tab dipindah dari `App.tsx` ke `TabStrip.tsx`.
- **Fokus tetap di terminal setelah tab diklik atau digeser.** Sebelumnya, menggeser atau mengklik tab yang sudah aktif
  memindahkan fokus ke tombol tab, jadi ketikan berikutnya tidak masuk ke terminal. Ditemukan saat mencoba geser tab
  dengan sesi SSH sungguhan. `keepFocus`, yang tadinya disalin di beberapa komponen, kini satu fungsi.
- **Tab bisa digeser untuk mengubah urutannya** (permintaan user), seperti di browser: tab
  mengikuti mouse dan tab lain bergeser memberi tempat (versi Java memakai garis penanda). Melepasnya jauh dari bilah tab membatalkannya. Urutannya berlaku juga untuk
  Ctrl+Tab, Ctrl+1 sampai Ctrl+9, dan "Tutup tab di kanan". Melepas tab ke window baru tetap di Backlog. Pelacakan
  seret kini dipakai bersama dengan seret file antar panel (`pointerDrag.ts`).
- **Pilih password di tombol inject** (permintaan user, ADR 0022). Panah di samping tombol membuka daftar password yang
  tersimpan: milik host itu, lalu milik profil user. Klik tombolnya sendiri tetap mengirim password host, atau membuka
  daftar itu kalau host-nya belum punya. Hotkey tidak berubah.
- **Profil user** (permintaan user, ADR 0023). Username, password login, dan password sudo bisa disimpan sekali di Kelola
  user lalu dipilih di form host dan Quick connect. Mengubahnya berlaku untuk semua host yang memakainya. Password
  root dan passphrase key tetap diisi per host. `HostSecrets` kini menerima id dan jenis password, supaya dipakai
  bersama oleh form host dan profil user.
- **Tombol mata di kolom dialog password Windows** (permintaan user, ADR 0024), untuk memeriksa password yang diketik.
  Isian selalu tersembunyi saat dialog dibuka, dan password yang sudah tersimpan tetap tidak bisa dilihat. Ikonnya
  `show` dan `hide` dari prototyper `termul-icon-pack`, mengikuti gaya ikon Line atau Flat di Pengaturan.
- **Tab dan Enter di dialog native Windows** (laporan user). Tab memindah fokus antar tombol, tetapi Enter tetap menekan
  tombol default: Tab ke "Ya" lalu Enter menjawab "Tidak", dan di dialog password, Tab ke "Batal" lalu Enter mengirim
  password. Kini Enter menekan tombol yang sedang difokus. Fokus awal dan jawaban bawaan pertanyaan berisiko tetap
  "Tidak".
- **Tombol password di terminal saat server memintanya** (permintaan user, ADR 0022). Seperti versi Java: saat baris
  kursor berupa prompt sudo atau su, tombol "Password sudo" atau "Password root" muncul di tengah bawah terminal. Klik
  mengirimnya dari vault lewat jalur yang sama dengan hotkey. Ikonnya `password` dari paket ikon. `ssh_inject` kini
  memberi tahu apakah password terkirim, supaya tombolnya kembali kalau dialognya dibatalkan. Pembacaan baris kursor
  dipakai bersama konfirmasi `exit` (`cursorLine` di `TerminalView.tsx`).

## 2026-12-16

- **File workspace VS Code keluar dari repo** (permintaan user). `termul-desktop-rust.code-workspace` tidak lagi
  dilacak dan `*.code-workspace` masuk `.gitignore`, karena isi workspace (folder repo lain yang dibuka bersama)
  berbeda di tiap komputer. File di komputer masing-masing tetap ada.
- **Quick connect dengan profil sementara** (permintaan user, ADR 0020). Tombol Tambah di panel host kini membuka menu
  "Profil baru" atau "Quick connect". Quick connect menyambung tanpa menyimpan profil: profilnya hanya di memori, tidak
  masuk daftar host atau vault, dan hilang saat tab terakhirnya ditutup. Password ditanyakan lewat dialog native setiap
  kali; host key dan sertifikat FTPS tetap diingat. Isian koneksi form host dipindah ke komponen `ConnectionFields`
  supaya dipakai bersama, isian awal host ke `EMPTY_HOST`, dan pilihan jump host ke `jumpHostsFrom` (`hosts.ts`).
- **Ikon `enable` dan `disable` disalin ulang dari prototyper `termul-icon-pack`** (permintaan user). Bentuk sakelar
  diganti simbol daya: utuh untuk Aktifkan, dicoret untuk Nonaktifkan, di Termul Line dan Termul Flat.

## 2026-12-15

Perbaikan dari build macOS pertama (laporan user). Dikerjakan sebelum Fase 4 atas permintaan user; centang Fase 4 di
plan menunggu konfirmasi user.

- **Window bisa digeser di macOS.** WebKit tidak mengenal CSS `app-region: drag`, jadi di macOS title bar memanggil
  `window_action("startDrag")` (`start_dragging` Tauri) saat area kosongnya ditekan. Dobel klik memperbesar window.
  Izinnya ikut `allow-window-action` yang sudah ada, tanpa izin `core:window` baru.
- **Tombol window native di macOS.** Ikon tombol buatan sendiri memakai font Segoe Fluent Icons yang tidak ada di
  macOS, jadi tidak tampil. `tauri.macos.conf.json` kini memakai traffic light native (`titleBarStyle: Overlay`), dan UI
  tidak merender tombol buatan sendiri di macOS (`src/platform.ts`). Title bar memberi ruang 76px di kiri. Titik tengah traffic light (`trafficLightPosition` y 21) sejajar dengan tengah title bar 36px; tinggi title bar di macOS dikunci 36px untuk semua kerapatan, karena posisi tombol tidak bisa diubah saat aplikasi berjalan. File ini juga
  menambah ikon macOS (`icon.png`, `icon.icns`, dibuat dari `icon.ico`) dan target bundle `app`/`dmg`.
- **Dialog secret dan konfirmasi native di macOS.** Sebelumnya `ask_secret` dan `confirm_risky` mengembalikan
  `Unsupported` di luar Windows, sehingga verifikasi host baru dan password dianggap batal. Kini memakai `NSAlert`
  (kolom `NSSecureTextField`) di main thread lewat `dispatch2::run_on_main`, dengan crate `objc2` versi yang sudah dibawa
  Tauri. Pertanyaan berisiko tetap berjawaban default "Tidak" (Return). Batasan: isi `NSString` dari kolom tidak bisa
  di-zero dari Rust; hasilnya disalin ke `Zeroizing` dan kolom dikosongkan. Konversi UTF-16 ke UTF-8 dipakai bersama
  oleh implementasi Windows dan macOS (`dialog::to_utf8`).
- **`.DS_Store` diabaikan git.** Finder membuatnya di setiap folder yang dibuka, jadi tidak boleh ikut ter-commit.
- **Clippy bersih di macOS.** Fungsi khusus Windows yang tidak terpakai di macOS diberi
  `cfg_attr(not(windows), allow(dead_code))`.

## 2026-12-11

- **Tombol Bersihkan di panel log** (permintaan user). Mengosongkan tampilan panel saja; file log tidak disentuh. Panel
  mengingat id catatan terakhir saat tombol ditekan (`afterClear`), lalu hanya menampilkan catatan yang datang sesudahnya.
  Penanda itu dipegang App, jadi log lama tidak muncul lagi saat panel ditutup lalu dibuka, sampai aplikasi dijalankan
  ulang. Tombolnya memakai ikon `clear` (penghapus) dari paket ikon, bukan `delete` (tempat sampah) yang terkesan
  menghapus file.
- **Dialog native mengikuti bahasa UI** (laporan user). Judul, isi, tombol (Ya/Tidak, Lanjut/Batal), dan judul dialog
  file sebelumnya selalu berbahasa Indonesia. Kini teksnya ada di `src-tauri/src/texts.rs` per bahasa, dengan struktur
  seperti `src/i18n`, dan bahasanya mengikuti setting `language` (ADR 0006 butir 4). Untuk itu `termul-platform` tidak
  lagi menulis label tombol sendiri: `SecretPrompt` menjadi `Prompt` dengan label tombolnya, dan dipakai juga oleh
  `confirm_risky`. Pesan error dari Rust masih berbahasa Indonesia (butir 5).
- **Ctrl+F selalu membuka pencarian TermUL** (permintaan user), juga di program layar penuh seperti pager psql, less,
  vim, dan nano. Sebelumnya tombolnya diteruskan ke program itu (di less dan vim artinya halaman berikutnya), sehingga
  hasil query psql yang tampil lewat pager tidak bisa dicari. Halaman berikutnya tetap bisa lewat Spasi atau PageDown,
  dan shortcut-nya bisa diganti di Pengaturan. Pencarian di layar penuh hanya mencakup yang sedang tampil, karena layar
  itu tidak punya scrollback.
- **Sorotan hasil pencarian terminal lebih jelas** (laporan user). Sebelumnya hasil hanya diberi bingkai 1px, dan
  bingkai itu disembunyikan xterm di layar penuh (pager psql, less, vim), sehingga di sana hanya hasil yang aktif yang
  terlihat. Kini setiap hasil juga diberi latar: kuning tema dicampur 30% dengan latar terminal, 60% untuk hasil yang
  aktif. Campuran ini membuat teks di atasnya tetap terbaca di tema gelap maupun terang. Catatan: saat terminal
  transparan (opacity di bawah 100% atau memakai gambar latar), xterm memakai renderer DOM. Renderer itu memberi warna
  latar lewat atribut `style`, yang diblokir CSP `style-src 'self'`, jadi latar ini, termasuk warna truecolor dari
  server, belum tampil di mode itu.
- **Hasil pencarian yang aktif tidak lagi menjadi teks terblok** (laporan user). Addon pencarian xterm memilih
  (select) hasil yang aktif, sehingga klik kanan dan Ctrl+C menyalinnya, bukan menempel atau menghentikan program.
  Addon itu juga memakai seleksi tersebut sebagai titik mulai pencarian berikutnya. Karena itu seleksinya kini hanya
  dipasang selama pencarian berjalan, lalu dibuang dan posisinya disimpan (`findWithoutSelection`). Hasil yang aktif
  cukup ditandai sorotan yang lebih pekat, buatan TermUL sendiri di lapisan atas (`markActive`): sorotan aktif dari addon
  kalah oleh sorotan hasil biasa, karena xterm menaruh decoration baru di depan decoration lama pada baris yang sama.
  Seleksi yang dibuat user sendiri tidak lagi dihapus saat form pencarian ditutup.
- **Upload setelah simpan di editor tampil di daftar pekerjaan file** (laporan user). Unduhan saat membuka file sudah
  tampil dengan progres, tetapi upload setiap kali file disimpan berjalan diam-diam sampai notifikasi "diunggah". Kini
  panel file host itu menampilkan baris "Simpan nama" dengan jumlah byte terkirim, tanpa tombol batal karena upload ini
  dijalankan Rust sendiri. Kemajuannya ikut di baris edit (`EditRow.sent`). Lewat sudo, isinya dikirim dulu ke file
  sementara dengan progres yang sama, lalu barisnya menulis "Dipasang lewat sudo…" selama script sudo memasangnya. Totalnya
  dihitung dari isi yang benar-benar dikirim (`Synced::upload_size`, tanpa CR dari CRLF), supaya bar-nya bisa penuh. `Synced::upload` kini menerima callback progres. Pembatas
  kiriman progres dari `Reporter` dipisah menjadi `Throttle` supaya dipakai keduanya.
- **Notifikasi sejajar dengan seluruh area kerja, bukan area terminal saja** (laporan user). Di tab SFTP saja, area
  terminal tidak tampil dan lebarnya 0, sehingga notifikasi ikut tidak terlihat. Saat panel file terbuka di samping
  terminal, notifikasi muncul di pojok area terminal, bukan di pojok kanan bawah tampilan. Kini acuannya `.panes`, yaitu
  terminal bersama panel file.
- **File di atas 50 MB bisa diedit setelah dikonfirmasi** (permintaan user). Sebelumnya ditolak. Kini dialog native
  "File besar" muncul sebelum file dibuka, dan setiap kali file di atas 50 MB disimpan, sebelum diunggah. Upload yang
  ditolak menjadi "belum terunggah", dan bisa diunggah dari daftar file yang diedit tanpa ditanya lagi. Batas keras naik menjadi 512 MB, karena isinya dibaca utuh
  ke memori; lihat ADR 0012 butir 11.
- **Teks "Tidak ada file yang sedang diedit" tidak lagi terlipat per kata** (laporan user). Barisnya ikut memakai grid
  baris file yang kolom pertamanya 16 px untuk ikon; kini memakai gaya `.empty` yang sudah ada.

## 2026-12-10

- **Pencarian di terminal bisa membedakan huruf besar dan kecil** (permintaan user): tombol "Aa" di form pencarian,
  atau Alt+C seperti di VS Code. Bawaannya tetap tidak membedakan, dan pilihannya tidak disimpan. Jumlah hasil dan
  sorotannya langsung dihitung ulang; addon pencarian xterm menyimpan hasil per kata tanpa melihat opsi ini, jadi hasil
  lamanya dibuang setiap kali opsi berubah. Aturan CSS tombol yang menyala (`aria-pressed`) kini berlaku untuk `.button`
  juga, bukan hanya `.plain`, sehingga tombol Urutkan di Kelola host ikut terlihat menyala selama mode urut.
- **Pencarian di terminal menampilkan jumlah hasil** (permintaan user), misalnya "2 dari 3", dan semua kata yang cocok
  diberi bingkai kuning tema terminal; yang sedang dipilih tetap terseleksi. Hanya bingkai, supaya warna teksnya tetap
  terbaca. Sorotan ini memakai API decoration xterm yang masih berstatus proposed, jadi terminal kini dibuat dengan
  `allowProposedApi`. Lebih dari 1000 hasil ditulis "Lebih dari 1000", karena xterm berhenti menyorot di situ.
- **Ctrl+F memfokuskan lagi kolom pencarian terminal yang sudah terbuka** (laporan user). Sebelumnya, setelah user
  mengklik terminal, Ctrl+F tidak berbuat apa-apa karena kolomnya hanya difokuskan saat pertama muncul (`autoFocus`),
  jadi kolomnya harus diklik dulu. Kini setiap Ctrl+F memfokuskan kolom itu dan memilih isinya, seperti di browser.
- **Deteksi OS server, dengan ikon OS di panel host, tab, dan Kelola host, seperti versi Java** (permintaan user).
  Setelah tab terminal tersambung, Rust menjalankan perintah tetap `cat /etc/os-release || cat /usr/lib/os-release`
  (`Connection::detect_os`, batas 10 detik dan 16 KB) di samping sesi, sekali per profil selama aplikasi berjalan;
  yang gagal dicoba lagi pada koneksi berikutnya. Isinya dari server, jadi diperlakukan tidak tepercaya
  (`termul_core::os`, port dari `OsInfo` Java beserta test-nya): id hanya `[a-z0-9._-]` sampai 32 karakter, teks dibuang
  karakter kontrolnya dan dipotong 80 karakter. Hasilnya disimpan di field `os` profil, dengan bentuk yang sama dengan
  versi Java, jadi profil hasil impor langsung berikon. Field ini hanya diisi deteksi: form Edit tidak bisa mengubahnya,
  dan nilai yang rusak dibaca sebagai belum terdeteksi. Ikon dipilih dari id, lalu `ID_LIKE` (Linux Mint memakai ikon
  Ubuntu), lalu ikon Linux; host yang belum terdeteksi memakai ikon host. Ikonnya 20 px di semua tempat (pilihan user), sedikit
  lebih besar dari ikon lain supaya logonya terbaca. Environment kini menjadi titik kecil di
  sudut ikon, dan tidak tampil untuk "Tanpa environment". Tab SFTP saja tidak mendeteksi: di server dengan
  `MaxSessions 1`, perintahnya bisa merebut satu-satunya channel dari panel file. Ikon `os-*` disalin dari prototyper.
  Sekalian diperbaiki: ikon dengan warna aksen hilang di tab aktif yang berlatar aksen; di sana aksennya kini mengikuti
  warna teks, seperti badge update. Integration test `os_server_terdeteksi_dari_os_release`.
- **Tab baru tidak lagi ikut membuka panel file** (laporan user). Status panel file tadinya satu untuk semua tab:
  begitu panel dibuka di satu tab (Ctrl+Shift+F, atau "Buka dengan panel file" di menu sebelumnya), setiap tab SSH yang
  dibuka sesudahnya langsung menampilkan panel file juga. Kini statusnya per tab (`toggledTab`), jadi tab baru selalu
  mulai dari terminal saja, dan menutup tab ikut membuang statusnya. Sekalian diperbaiki: shortcut panel file membaca
  tab aktif dari state yang bisa basi, karena handler shortcut global hanya dipasang ulang saat dependensinya berubah;
  kini lewat `tabKey` yang diperbarui setiap render, seperti shortcut tab lainnya.
- **Ikon di tab menjadi 16 px** (permintaan user), dari 14 px: ikon terminal lokal, ikon SFTP saja, dan tombol tutup
  tab. Sekarang memakai ukuran bawaan `Icon`, sama dengan ikon lain. Tinggi tab tidak berubah.
- **Panel host bisa dilipat** (permintaan user). Tombol ikon bilah samping di title bar, tepat setelah wordmark, dan
  shortcut `Ctrl+Shift+B` (bisa diganti di Pengaturan; bukan Ctrl+B, yang dipakai tmux sebagai prefix). Area kerja
  langsung memakai lebar yang dibebaskan. Statusnya disimpan di pengaturan `sidebarHidden`, jadi tetap terlipat setelah
  TermUL dibuka lagi. Selama terlipat, workspace kosong memberi tahu cara membukanya. Ikon `sidebar` sudah ada di kedua
  paket ikon, tinggal didaftarkan.
- **Tab SFTP saja, tanpa terminal, seperti "Buka SFTP saja" di versi Java** (permintaan user). Dari menu klik kanan
  host. Rust tetap menyambung dan login seperti biasa (host key, vault, jump host), tetapi tidak membuka channel shell
  (`ssh_open` dengan `files_only`), jadi di server hanya ada subsystem SFTP. Panel file mengisi seluruh area kerja,
  tanpa pengatur lebar dan tombol tutup, dan tab-nya bertanda ikon SFTP. Karena tanpa shell tidak ada output yang
  menandai koneksi putus, `Connection::closed()` di `termul-ssh` memeriksa koneksinya tiap 500 ms; koneksi yang putus
  disambung ulang otomatis seperti tab terminal. Pengatur sambungan memakai ulang `TerminalView` yang disembunyikan,
  supaya logika sambung ulang tidak ditulis dua kali. Integration test `koneksi_tanpa_shell_tahu_saat_diputus_server`.
- **Menu klik kanan di panel host, seperti versi Java** (permintaan user). Isinya tergantung yang diklik:
  - host: Buka terminal, Buka SFTP saja, Edit, Duplikat, Tambah/Hapus dari favorit, Nonaktifkan, Hapus;
  - grup: Host baru di grup ini, Ganti nama, Hapus grup;
  - terminal lokal: Buka terminal, Nonaktifkan;
  - ruang kosong: Host baru.

  Yang tidak dibawa dari Java: bagian FTP (Rust belum punya FTP), "Jadikan default" untuk terminal lokal, pilih banyak
  host di panel, dan submenu profil sensitif. Menunya ada di `HostPanelMenu.tsx` dan memakai ulang `Menu`,
  `ConfirmDialog`, dan `FileFieldDialog` (sekarang juga dipakai untuk ganti nama grup).

  Penyatuan duplikasi: `groupParent`, `groupLabel`, dan `hostsWithin` pindah dari `GroupDialog` ke `hosts.ts`, dan
  pembuatan permintaan duplikat host menjadi `duplicateChange`, yang dipakai Kelola host dan menu ini.
- **Grid titik dengan lensa kursor di workspace kosong** (permintaan user). Selama belum ada tab, area kanan berisi
  grid titik redup. Titik di sekitar kursor membesar, menyala dengan warna aksen, dan terdorong keluar seperti di bawah
  kaca pembesar; lensanya mengejar kursor dengan halus dan memudar saat kursor keluar. Ini menggantikan jejak partikel
  yang sempat dibuat hari yang sama, karena yang dimaksud user efek seperti ini. Canvas-nya transparan, jadi latar tetap
  warna tema; warnanya dari `--foreground` dan `--accent`, dan digambar ulang saat tema diganti. Animasinya hanya
  berjalan selama lensa bergerak. Kalau Windows meminta animasi dikurangi, gridnya diam tanpa lensa. Tanpa pengaturan
  baru. Logikanya di `dotLens.ts`, gambarnya di `DotGrid.tsx`.
- **Terminal lokal masuk Kelola host, dan host atau terminal lokal bisa dinonaktifkan** (permintaan user). Kelola host
  punya tampilan "Terminal lokal" berisi shell yang terdeteksi, dengan tombol Buka dan Nonaktifkan; shell tidak bisa
  diedit atau dihapus karena daftarnya dideteksi dari shell yang terpasang. Host mendapat tombol Nonaktifkan/Aktifkan
  di panel detail, juga untuk beberapa host sekaligus. Yang nonaktif tidak tampil di panel host, tetapi tetap ada di
  Kelola host (redup, dengan badge "nonaktif") dan tetap bisa disambungkan dari sana, juga tetap bisa dipakai sebagai
  jump host. Grup yang semua host-nya nonaktif ikut tersembunyi di panel. Daftarnya disimpan di pengaturan
  `disabledHosts` (id host, atau `shell:<key>` untuk terminal lokal), jadi format `profiles.json` tidak berubah. Id
  host yang dihapus ikut dibuang dari daftar itu.
- **Ikon Nerd Font di prompt terminal tidak lagi tampil sebagai kotak** (laporan user). Prompt seperti oh-my-posh dan
  starship memakai ikon di area Private Use Unicode, yang tidak diisi font cadangan Windows. Nerd Font yang terpasang
  kini dicari sendiri (`symbolFont.ts`: font Symbols Nerd Font, lalu varian Mono, lalu Nerd Font lain) dan disisipkan
  di rantai font terminal setelah font pilihan user dan Cascadia Mono, jadi hanya dipakai untuk glyph yang tidak ada di
  font itu. Tanpa pengaturan baru. Kalau tidak ada Nerd Font yang terpasang, ikonnya tetap kotak.

## 2026-12-09

- **Merah penanda host sensitif menjadi satu variabel CSS `--guard`** (penyatuan duplikasi). Warnanya tadinya ditulis
  langsung di bingkai host sensitif dan label PROD, dan kini juga dipakai kunci host sensitif.
- **Panel bawah dengan status internet dan jam, seperti versi Java** (permintaan user). Panel tipis di bagian paling
  bawah window, selalu tampil tanpa pengaturan. Isinya titik status dengan latensi (hijau, kuning mulai 300 ms, merah
  "Offline"), lalu tanggal dan jam komputer ini yang diperbarui tiap detik. Pemeriksaannya meniru `NetworkProbe` versi
  Java dan dilakukan Rust (`network_check`): TCP connect tanpa mengirim data ke 1.1.1.1, 8.8.8.8, lalu 9.9.9.9 di port
  443, dengan batas 3 detik per alamat. UI memeriksa tiap 15 detik saat online dan tiap 3 detik saat offline, dan klik
  memeriksa saat itu juga. Animasi, monitor CPU/RAM, dan streak dari panel bawah versi Java sengaja tidak dibawa, supaya
  tetap sederhana.
- **Alt+F4 di terminal menutup TermUL, dan Alt tidak lagi mengubah mouse** (laporan user). xterm.js menganggap Alt+F4
  tombol terminal: kodenya dikirim ke server dan event-nya dibatalkan, jadi window tidak tertutup. Kini Alt+F4 tidak
  diteruskan ke server, dan App.tsx menutup window lewat aksi `close`, jalan yang sama dengan tombol tutup, sehingga
  konfirmasi tetap muncul. Alt+F4 juga masuk daftar kombinasi yang tidak bisa dipakai untuk shortcut. Selain itu, Alt di
  xterm.js mengubah kursor menjadi `+` dan Alt+seret memilih kolom (kotak), mode yang tidak ada di versi Java dan tidak
  bisa dimatikan lewat opsi. Klik dengan Alt kini diganti klik yang sama tanpa Alt (`ignoreAltSelect`), kursornya tetap
  seperti biasa, dan `altClickMovesCursor` dimatikan supaya Alt+klik tidak mengirim tombol panah ke server. Diuji lewat
  aplikasi dengan data palsu: Alt+F4 dari terminal memunculkan konfirmasi keluar, dan Alt+seret memilih per baris. Alt+F4 dengan keyboard sungguhan
  dikonfirmasi user.
- **Host di panel kiri dibuka dengan klik dua kali** (permintaan user). Klik sekali kini hanya memilih host, yang
  ditandai warna pilihan seperti baris terpilih di Kelola host, supaya klik yang tidak disengaja tidak langsung membuka
  koneksi. Enter pada host yang difokus tetap membuka terminal, begitu juga Enter di kolom cari untuk hasil pertama.
- **Konfirmasi sebelum menutup tab atau TermUL, seperti versi Java** (permintaan user). Tab hanya ditanyakan kalau
  sesinya masih tersambung, masih ada transfer file, atau ini tab terakhir host yang file-nya sedang diedit; pesannya
  menyebut transfer yang dibatalkan dan edit yang ikut ditutup. TermUL selalu ditanyakan, dengan daftar sesi, transfer,
  dan edit yang masih aktif kalau ada. Tombol tutup, Alt+F4, dan taskbar semuanya ditahan Rust (`CloseRequested`) lalu
  ditanyakan UI, yang menutup lewat aksi window baru `quit`. Kalau UI belum siap, window langsung tertutup supaya tidak
  tertahan. Update yang dipasang dari aplikasi tidak ikut ditanyakan, karena sudah dikonfirmasi di dialog update.
  `EditRow` kini membawa id host-nya, supaya UI tahu edit mana yang ikut ditutup bersama tab.
- **Bell terminal seperti versi Java** (permintaan user). Saat server mengirim bell (BEL), misalnya Tab tanpa hasil di
  shell, TermUL membunyikan suara sistem Windows (`MessageBeep(MB_OK)`, sama dengan `Toolkit.beep()` di Java) dan
  menggetarkan isi window. Getarannya memakai rumus `ShakeEffect` versi Java (26 langkah × 16 ms, 14 px, sinus yang
  meredam), dan bell yang datang selagi masih bergetar memulai getarannya dari awal. Keduanya bisa dimatikan di
  Pengaturan > Terminal (`bellSound`, `bellShake`; aktif di config lama, seperti versi Java). Bell berasal dari output
  server yang tidak tepercaya, jadi bunyinya dibatasi paling sering sekali per 150 ms. Batas ini dipegang Rust
  (`BellLimit`), dan UI juga tidak memanggilnya lebih sering supaya IPC tidak kebanjiran. Di OS selain Windows, bell
  belum berbunyi.
- **Pencarian di Pengaturan > Shortcut** (permintaan user). Mencari di nama aksi dan kombinasi tombolnya, jadi
  "ctrl k" juga menemukan shortcut yang memakai Ctrl+K. Kelompok yang kosong disembunyikan. Pencocokan per kata dari
  pencarian host dan host key kini satu fungsi bersama, `matchesWords` di `search.ts`, yang juga dipakai di sini.
- **Sakelar aktif/nonaktif di setiap shortcut** (permintaan user). Shortcut yang dinonaktifkan tidak dijalankan, tetapi
  kombinasinya tetap tersimpan dan tampil dicoret, sehingga saat diaktifkan lagi kembali seperti semula. Ini berbeda
  dengan Backspace saat merekam, yang menghapus kombinasinya. Daftarnya disimpan di pengaturan baru `disabledShortcuts`
  (dirapikan Rust: hanya nama aksi yang sah, urut, tanpa duplikat). Selama nonaktif, kombinasinya tetap tidak bisa
  dipakai aksi lain, supaya tidak bentrok saat diaktifkan lagi. Ikonnya `enable` dan `disable`, disalin dari prototyper
  `termul-icon-pack` ke Termul Line dan Termul Flat.
- **Pengaturan yang dimuat dilengkapi nilai bawaan** (ditemukan saat menambah `disabledShortcuts`). Selama `tauri dev`
  memakai binary Rust lama, field baru tidak dikirim, dan Pengaturan gagal dibuka karena membaca field itu. Sekarang
  field yang hilang diisi bawaan (`withDefaults` di `useSettings.ts`).
- **Warna teks redup menjadi variabel `--muted-text`.** Nilai `color-mix(...)` yang sama sebelumnya ditulis di tujuh
  tempat di `styles.css`.
- **Notifikasi koneksi gagal hilang sendiri setelah 30 detik** (permintaan user). Sebelumnya kegagalan di tab belakang
  tidak pernah hilang sendiri, sehingga banyak tab ke host yang sama memenuhi layar. Lamanya sama di tab mana pun, supaya
  timer tidak mulai lagi setiap pindah tab. Notifikasi lain tetap 8 detik, dan peringatan keamanan (misalnya host key
  berubah) tetap tidak hilang sendiri.
- **Ikon SFTP dan FTP disalin ulang dari prototyper `termul-icon-pack`.** SFTP kini folder dengan gembok; FTP adalah
  folder tanpa gembok (bentuk SFTP yang lama). FTP belum didaftarkan di `ICON_NAMES`, karena FTP masih di Backlog.
- **Notifikasi selalu di depan dan di tempat yang sama** (permintaan user). Dulu setiap dialog (Kelola host, Pengaturan,
  Kelola snippet) punya wadah notifikasinya sendiri, di posisi berbeda. Notifikasi dibuat ulang setiap pindah antara
  dialog dan workspace, sehingga timer-nya mulai lagi dari awal; dengan Kelola snippet terbuka, notifikasi bahkan tampil
  dua kali. Sekarang ada satu wadah (`ToastHost`) di pojok kanan bawah area terminal. Selama ada dialog terbuka,
  wadahnya dipindah ke dialog paling atas, karena yang di luar dialog modal tidak bisa diklik, termasuk popover (sudah
  dicoba). Isinya dirender lewat portal, jadi tidak dibuat ulang. Timer-nya kini memakai Web Animations, karena animasi
  CSS mulai dari awal setiap elemennya dipindah. Timer tetap berhenti selagi notifikasi ditunjuk mouse atau difokus.
  Akibatnya, di dalam dialog notifikasi bisa menutupi tombol di pojok kanan bawah sampai hilang atau ditutup.
  Aturan warna pesan error di dialog (`.modal [role="alert"]`) kini tidak mengenai notifikasi, yang juga
  `role="alert"`; sebelumnya seluruh teks notifikasi gagal ikut merah selama berada di dalam dialog.
- **Tombol kunci vault pindah ke Pengaturan > Keamanan** (permintaan user). Di panel kiri tombol itu jarang dipakai dan
  menyesakkan baris tombol bawah, yang kini juga memuat Snippet. Di Pengaturan, barisnya juga menyebut keadaan vault
  sekarang: terbuka, terbuka sendiri karena diingat di PC ini, atau terkunci.
- **Dialog pilihan impor tidak lagi menutup dialog yang membukanya** (ditemukan saat membuat snippet). React meneruskan
  event `close` dari dialog pilihan sumber impor ke dialog induknya, sehingga memilih sumber di Kelola host ikut menutup
  Kelola host. Sekarang event-nya dihentikan, seperti di dialog editor dan host key.
- **Komponen impor, ekspor, dan kelola grup dipakai ulang untuk snippet.** `ImportButton` dan `ExportDialog` menerima
  teks dan fungsi IPC-nya dari pemanggil, dan isi `GroupDialog` dipindah ke `NameListDialog`, yang juga dipakai Kelola
  kategori snippet. `ConfirmDialog` bisa menampilkan perintah di bawah isinya. Font mono yang ditulis ulang di 13
  tempat di CSS menjadi variabel `--mono`.
- **Seleksi teks terminal seperti TermUL Java** (permintaan user), ditiru dari `ZoomableTermWidget` dan
  `ShiftClickSelectionTest` di versi Java:
  - Klik dengan mouse yang bergeser sedikit tidak lagi memblok satu karakter. Gerakan yang belum keluar dari sel tempat
    klik dimulai diabaikan; begitu pindah sel, seleksi dibuat dari titik klik seperti biasa. Tidak berlaku saat program
    di server memakai mouse (htop, mc).
  - Double-click memilih satu kata: huruf, angka, dan `_`. Pada `dashboard.pelangi.co.id-le-ssl.conf` hanya kata yang
    diklik yang terpilih, bukan seluruh nama file. Drag sesudahnya memperluas per kata. Shift+klik memperluas seleksi;
    xterm.js sudah melakukannya.
- **Folder terlarang di panel PC juga dikenali untuk path yang belum ada** (ditemukan CI). Path file baru, misalnya
  tujuan unduhan, tidak di-resolve kalau belum ada. Akibatnya path yang ditulis lewat nama pendek Windows (`RUNNER~1`)
  atau symlink tidak dikenali sebagai bagian folder terlarang. Sekarang bagian path yang sudah ada di-resolve dulu, lalu
  sisanya disambung. Test yang sudah ada gagal tanpa perbaikan ini kalau folder temp memakai nama pendek, seperti di CI.
- **Test unduhan besar lolos di Linux.** `docker cp` membawa mode file lokal (hanya pemilik), sehingga user di container
  tidak bisa membacanya. Test kini membuka izin baca file itu dulu.
- **Gaya tab seperti versi Java** (permintaan user). Pengaturan > Tampilan mendapat pilihan "Gaya tab": Ikuti tema
  (bawaan, tampilan lama) atau salah satu dari 8 gaya versi Java (Kartu, Garis bawah, Garis atas, Kapsul, Indikator,
  Solid, Browser, Powerline), disimpan sebagai `tabStyle` di config. Bentuknya ditiru dari `TermTabbedPaneUI` di versi
  Java. Tab aktif gaya Browser menyatu dengan terminal walaupun latarnya tembus: latar strip tab digambar di sekeliling
  tab aktif, bukan di bawahnya.
- **Sudut highlight item disamakan** (permintaan user). Item terpilih di menu samping Pengaturan, Kelola host, dan
  Rilis, baris host, tab, serta badge di title bar memakai `--radius` (radius panel), sehingga lebih bulat daripada
  tombol lain. Sekarang memakai `--control-radius` seperti tombol dan item menu.
- **Aturan pakai ulang di AGENTS.md** (permintaan user): gaya, komponen, dan logika yang dipakai berulang dibuat sekali
  lalu dipakai ulang.
- **Tombol panel file di title bar dihapus** (permintaan user). Tombol itu berdiri sendiri di title bar setelah tab
  pindah ke atas area kerja. Panel file kini dibuka dan ditutup dengan `Ctrl+Shift+F` (bisa diganti di Pengaturan), dan
  ditutup juga lewat tombol tutup di panel itu.
- **Shortcut panel file disamakan dengan TermUL Java** (permintaan user): panel file kini `Ctrl+Shift+F`, dan
  `Ctrl+Shift+E` membuka daftar file yang sedang diedit, seperti `SFTP` dan `EDIT_TRACKER` di versi Java. Cari di
  terminal pindah dari `Ctrl+Shift+F` ke `Ctrl+F` supaya lebih mudah. Di prompt shell, `Ctrl+F` tidak lagi sampai ke
  bash (artinya geser kursor ke kanan, sama dengan panah kanan). Saat program layar penuh seperti nano, vim, atau less
  berjalan, tombol pencarian diteruskan ke program itu: layar alternatif tidak punya scrollback untuk dicari, dan
  `Ctrl+F` di vim/less berarti halaman berikutnya. `Ctrl+W` tidak dipakai karena di bash menghapus kata dan di nano
  adalah pencarian nano sendiri.
- **Tab terminal dipindah dari title bar ke atas area kerja** (permintaan user), di atas terminal dan panel file. Title
  bar kini hanya berisi logo, tombol, dan area untuk menyeret window. Gaya tab dari tema (pill, underline, block,
  folder) tetap berlaku. Bar tab hanya tampil kalau ada tab.
- **Semua tombol punya gaya hover dan tekan** (permintaan user). Sebelumnya tombol biasa di tema bawaan tidak berubah saat
  ditekan, dan tombol ikon, menu, breadcrumb, tab, serta tombol title bar dan window hanya punya hover. Sekarang tekan
  sedikit lebih pekat daripada hover, mengikuti gaya tombol tema; judul kolom dan tombol Update mendapat hover; tombol
  nyala/mati seperti Panel PC terlihat menyala; tombol yang nonaktif tidak bereaksi. Gayanya kemudian disatukan
  (permintaan user): satu aturan di `styles.css` memberi hover (`--hover`) dan tekan (`--active`) ke semua `<button>`
  selain `.button` yang gayanya dari tema. Aturan `:hover`/`:active` per tombol dihapus. Tombol yang warnanya lain cukup
  mengganti `--button-hover`/`--button-active` (tombol tutup window, badge Update, pilihan impor, item yang terpilih),
  jadi tombol baru otomatis ikut. Hover dan tekan `.button` netral (Kelola host, Pengaturan, Impor, Edit) di gaya
  outline dan soft hampir tidak terlihat, karena dicampur dari `--secondary` yang sudah dekat ke latar (beda sekitar
  4%). Sekarang dicampur dari `--tint`, yaitu `--secondary` setengah warna teks. Akibatnya tombol netral gaya soft juga
  sedikit lebih terang saat diam.
- **Ikon `home` dari prototyper `termul-icon-pack`** disalin ke Termul Line dan Termul Flat. Dipakai di tombol folder
  home panel server, menggantikan teks `~`, dan di tombol baru Home di panel PC (`~` di panel PC kini juga berarti folder
  home Windows). Warna aksen Termul Line tetap kuning ikon aplikasi, berbeda dengan pink di prototyper.
- **Tombol di bawah daftar host dibagi dua baris** (permintaan user): Kelola host dan Pengaturan di baris pertama;
  Impor (kalau belum ada host), Log, dan Kunci/Buka vault di bawahnya. Semua tombol kini berlabel.
- **Mengetik langsung untuk melompat ke file** (permintaan user), di panel server dan panel PC: mengetik di mana pun di
  panel, selain kotak isian, menyorot nama pertama yang diawali teks itu, atau yang memuatnya kalau tidak ada. Yang diketik
  tampil di atas daftar dan hilang setelah 1 detik tanpa ketikan.
- **Panel PC: Edit, bukan Buka, untuk file** (laporan user tentang `.js`). Membuka file PC kini memakai aturan yang sama
  dengan file server: program bawaan Windows kalau aman, editor untuk teks yang dijalankan Windows seperti `.js` atau
  `.ps1`, dan file biner seperti `.exe` tidak dibuka. Sebelumnya `.js` ditolak sama sekali, karena Windows menjalankannya
  dengan Windows Script Host.
- **Area kerja tanpa tab memakai warna tema** (permintaan user). Sebelumnya area itu selalu memakai warna dan gambar latar
  terminal; sekarang keduanya hanya dipakai selama ada terminal yang terbuka.
- **File server yang dijalankan Windows dan bukan teks tidak dibuka di editor** (laporan user tentang `.jar`). `.jar`,
  `.exe`, dan sejenisnya sengaja tidak pernah dibuka dengan program bawaannya, karena itu berarti menjalankan program dari
  server di PC. Sebelumnya file seperti itu jatuh ke editor dan tampil sebagai sampah; sekarang ditolak dengan pesan untuk
  mengunduhnya dan membukanya dari Explorer. Keputusannya diambil sebelum mengunduh, dari 8 KB pertama file di server, jadi
  file besar tidak diunduh sia-sia. Skrip teks seperti `.sh` tetap dibuka di editor (ADR 0012).
- **Panel file PC di samping panel server** (permintaan user, seperti versi Java): tombol di toolbar panel server menyalakan
  panel PC di kiri, dengan pilihan drive, breadcrumb, saring, urut, buka, Explorer, ganti nama, folder baru, dan hapus ke
  Recycle Bin. Unggah dari panel PC dengan tombol atau dengan menariknya ke panel server; unduh langsung ke folder panel PC
  dengan tombol atau dengan menariknya ke panel PC. Folder data TermUL, data versi Java, dan `~/.ssh` dilindungi (ADR 0014).
- **Path panel file sebagai breadcrumb** (permintaan user): klik satu bagian path untuk membuka folder itu; klik dua kali
  atau `Ctrl+L` untuk mengetik path, Enter membuka dan Esc membatalkan. Klik satu kali menunggu 250 ms, supaya klik dua
  kali tidak sempat membuka folder. Path yang panjang digulir supaya folder terakhir selalu terlihat.

## 2026-12-08

- **Kelola editor seperti versi Java** (permintaan user): Pengaturan → Umum → Kelola editor berisi daftar editor berurutan
  dengan nama, program, argumen (`{file}` untuk path file), dan mask seperti `*.php;*.html`. File dibuka dengan editor
  pertama yang mask-nya cocok, dan semua editor ada di Buka dengan → Edit dengan. Program dipilih lewat dialog native, dan
  program atau argumen yang baru disetujui lagi lewat dialog native sebelum disimpan (ADR 0012).
- **Buka dengan** (permintaan user): klik kanan file → Buka dengan menampilkan program yang direkomendasikan Windows untuk
  jenis itu, dengan ikonnya, ditambah "Program lain…". Pilihan "Selalu buka .xyz dengan program yang saya pilih" disimpan di
  TermUL saja; default Windows tidak berubah. Daftarnya ada di Pengaturan → Umum dan bisa dikembalikan ke bawaan. Program
  yang menjalankan isi file (PowerShell, wscript, Git Bash, dan sejenisnya) tidak ditawarkan dan ditolak (ADR 0012).
  Jenis file mengikuti aturan Windows: `.env` dan `.bash_history` adalah ekstensinya sendiri. Kalau Windows tidak
  merekomendasikan apa pun, misalnya untuk `.bash_history` atau `Makefile`, daftarnya berisi editor teks. File tanpa
  ekstensi bisa diberi satu program bersama.
- **Kolom panel file bisa dipilih** (permintaan user): Ukuran, Diubah, Izin, dan dua kolom baru, Pemilik dan Grup, lewat
  klik kanan di judul kolom atau menu ⋯ → Kolom. Pilihannya tersimpan di `fileColumns`. Kolom yang tidak muat disembunyikan
  dari yang paling kanan, supaya nama tetap terbaca; menu Kolom menyebutkannya.
- **Ubah izin dengan centang** (permintaan user), untuk user yang belum hafal angka oktal: Pemilik, Grup, dan Lainnya ×
  Baca, Ubah, Jalankan (untuk folder: Buka folder), setuid/setgid/sticky di bagian Lanjutan, dan peringatan kalau semua user
  bisa mengubahnya. Angka oktal tetap ada dan selalu sama dengan centangnya. Kalau beberapa file berizin berbeda, kotak yang
  berbeda tampil setengah dan hanya bit yang diubah user yang diterapkan, sehingga izin lain di setiap file tidak berubah.
- **File server dibuka dengan program bawaan Windows** (permintaan user). Bawaannya, Edit dan Lihat saja memakai program
  yang dikaitkan Windows dengan jenis file itu, seperti klik dua kali di Explorer; pengaturan "Buka file server dengan"
  bisa diganti ke editor pilihan. Jenis yang dijalankan Windows dan program penjalan script tidak pernah dipakai; file
  seperti itu dibuka dengan editor (ADR 0012).
- **Ikon file di panel sama dengan program yang akan membukanya** (permintaan user). Ikonnya diambil dari Windows
  berdasarkan ekstensi saja, tanpa membuka file-nya, dan dikirim sebagai PNG lewat `blob:` sehingga CSP tidak berubah.
  File yang akan dibuka dengan editor memakai ikon editor. Folder dan symlink tetap memakai ikon TermUL.
- **Perbaikan keamanan: variabel `ELECTRON_*`, `NODE_*`, dan `VSCODE_*` dibuang saat aplikasi mulai.** Saat dijalankan
  dari debugger VS Code, `ELECTRON_RUN_AS_NODE` terwarisi ke VS Code yang membuka salinan file server, dan VS Code
  menjalankan isi file itu sebagai JavaScript, bukan membukanya (ADR 0012).
- **Kelola known hosts** (permintaan user, seperti versi Java). Pengaturan → Keamanan → Known hosts menampilkan semua host
  key yang dipercaya, dengan pencarian, hapus, dan tombol buka folder. Tombol "Host key" di Kelola host menampilkan yang
  berlaku untuk satu host, pengganti "Lupakan host key" di versi Java. Setelah dihapus, host itu ditanyakan lagi seperti
  host baru. Konfirmasinya dialog native yang isinya disusun Rust dari file, jadi webview tidak bisa menghapus key
  diam-diam, dan tidak ada cara menambah key dari layar ini. Komentar dan baris lain di `known_hosts` tidak berubah.
- **Periksa update dan "Yang baru"** (permintaan user, seperti versi Java). Aplikasi memeriksa GitHub Releases 20 detik
  setelah dibuka lalu setiap 12 jam, dan menampilkan tombol "Update x.y.z" di title bar kalau ada versi baru. Di
  Pengaturan → Tentang ada pemeriksaan manual, pilihan untuk mematikan yang otomatis, dan catatan rilis. Setelah versinya
  naik, "Yang baru" ditawarkan sekali; isinya 10 versi terakhir dengan daftar versi di kiri. Tidak ada yang diunduh atau
  dipasang sendiri; tombolnya membuka halaman rilis di browser (ADR 0010). Dependensi baru: `ureq` dan `semver`.
- **Perbaikan: installer dan uninstaller Windows memakai ikon bawaan NSIS.** Sekarang memakai ikon TermUL, sama seperti
  aplikasinya. Installer v0.1.0 yang sudah terbit masih memakai ikon lama.
- **Repo dibuka untuk umum, dengan README dan script rilis** `tools/release.ps1`. Script itu hanya merilis commit `main`
  yang bersih, sudah di-push, dan lolos CI, lalu menyertakan lisensi pihak ketiga dan hash SHA-256. Path PC pembuat
  (`C:\Users\...` dari pesan panic Rust) dibuang dari exe, dan rilis dibatalkan kalau masih ada. Panduannya di
  `docs/RELEASE.md`. Sebelum dibuka, seluruh riwayat commit diperiksa: tidak ada secret, server, atau IP asli.
- **Perbaikan: warna tema TermUL Gelap belum sama dengan versi Java.** Warna UI, terminal, dan 16 warna ANSI sekarang
  sama dengan tema "TermUL" yang dipakai user di versi Java: latar `#0F1316` dengan aksen kuning `#F0B34A`. Warna kolom
  isian yang tidak ada di file temanya mengikuti hasil hitungan FlatLaf, dan warna bahaya mengikuti dialog versi Java.
  Tema lain tidak berubah.
- **Perbaikan: panel di luar terminal tetap tembus walaupun latar window "Tanpa blur".** Panel dibuat 88% pekat supaya
  blur, acrylic, atau mica di belakang window terlihat, tetapi itu juga berlaku tanpa efek latar, sehingga desktop
  terlihat tajam di balik panel. Sekarang panel penuh kalau tanpa efek latar.
- **Wordmark di title bar memakai ikon TermUL dan garis bawah kuning**, seperti versi Java: ikon aplikasi (diambil dari
  `icon.ico` yang sama, 16/24/32 px sesuai DPI), lalu `termul_` dengan garis bawah amber (`#f0b34a`, atau `#b07410` di
  tema terang supaya terbaca) yang berkedip seperti kursor; kedipan mati kalau Windows diatur untuk mengurangi animasi.
  Kedipnya memakai timer, bukan animasi CSS: animasi CSS membuat WebView2 menggambar ulang sekitar 430 kali per detik
  walaupun window diam, sehingga window terasa berat saat digeser di layar laptop (GPU Intel menampilkan hasil render
  NVIDIA). Dengan timer hanya 2 kali per detik. Vite tidak lagi menyisipkan aset kecil sebagai `data:`, karena CSP
  melarangnya.
- **Gambar latar terminal** (dari Backlog, dikerjakan atas permintaan user): tanpa gambar, file gambar, atau wallpaper
  desktop, dengan pengaturan kejelasan (bawaan 40%, seperti versi Java) dan blur, di Pengaturan → Terminal. Gambarnya
  ditutup warna latar tema sesuai kejelasannya, dan seluruh latar tetap mengikuti opasitas terminal. Rust membaca gambar
  dari path di config dan hanya mengirimnya kalau memang gambar; CSP ditambah `img-src blob:` (ADR 0009). File yang
  bukan gambar ditolak dengan pesan, dan gambar sebelumnya tidak dipakai lagi.
- **Perbaikan: huruf di terminal terlihat terlalu tebal.** Renderer WebGL xterm.js tidak bisa menggambar huruf dengan
  anti-aliasing yang benar di atas latar transparan, padahal latar terminal transparan selama opasitasnya di bawah 100%
  (bawaannya 70%). Sekarang latar transparan memakai renderer DOM, dan WebGL hanya dipakai saat opasitas 100%, dengan
  latar penuh. Dibandingkan lewat screenshot di ketiga kombinasi. Renderer DOM sedikit lebih lambat untuk output yang
  sangat banyak.
- **Shortcut bisa diganti, dan ada shortcut ukuran font terminal** (dari Backlog, dikerjakan atas permintaan user).
  `Ctrl+=` memperbesar, `Ctrl+-` memperkecil, dan `Ctrl+0` mengembalikan ukuran font terminal; ukurannya ikut tersimpan.
  Kategori Shortcut di Pengaturan menampilkan semua shortcut. Shortcut diganti dengan mengklik lalu menekan kombinasi
  baru, dimatikan dengan Backspace, dan dikembalikan ke bawaan dengan tombolnya. Kombinasi yang sudah dipakai aksi lain,
  dipakai untuk menempel/menyalin, atau tanpa Ctrl/Alt (selain F1–F12) ditolak dengan alasannya. Yang disimpan di
  `config.json` (`shortcuts`) hanya yang berbeda dari bawaan, dan Rust membuang isi yang tidak wajar. Tombol dibaca dari
  posisinya di keyboard, jadi tetap sama di layout lain. Tooltip, label password sudo/root, dan judul dialog ikut
  menampilkan shortcut yang berlaku. Shortcut di dalam Kelola host (Ctrl+F, Ctrl+N, F2, dan lainnya) belum bisa diganti.
- **Pratinjau font di Pengaturan.** Setiap font di daftar pilihan ditulis dengan font itu sendiri. Di bawah Font window
  ada contoh teks UI, dan di bawah Font terminal ada contoh baris shell berisi huruf yang sering tertukar (`0O 1lI`),
  simbol, dan garis kotak, dengan ukuran yang sedang dipilih.
- **Grup di panel host bisa dibuka dan ditutup**, dan statusnya disimpan di `config.json` (`collapsedGroups`), jadi
  tetap sama setelah aplikasi dibuka lagi. Grup yang tertutup menampilkan jumlah host di dalamnya. Selama mencari, semua
  grup dibuka tanpa mengubah yang tersimpan. Perilaku dan bentuk kuncinya (`group:<path>`) sama dengan versi Java.
- **Tes koneksi menampilkan kemajuan per langkah**: menghubungi setiap server di rute (termasuk jump host) dan memeriksa
  host key, login, lalu menutup sesi. Langkah yang sedang berjalan memakai ikon loading yang berputar. Rust mengirim
  kemajuannya lewat channel saat setiap server tercapai, dan setiap langkah tampil paling sedikit 450 ms supaya server di
  jaringan lokal tidak terlihat selesai sekaligus. Langkah yang tidak sempat dikerjakan karena tes gagal tidak ditampilkan.
- **Ekspor profil** dari Kelola host (tombol Ekspor atau `Ctrl+E`), seperti versi Java: pilih semua host, yang tampil di
  daftar, atau yang dipilih; lihat isinya; lalu salin sebagai JSON atau simpan lewat dialog "Simpan sebagai" Windows
  (menimpa file ditanyakan dulu, penulisan atomic). Bentuk file sama dengan file Ekspor versi Java, jadi bisa diimpor
  oleh kedua versi. Isinya tanpa password karena profil memang tidak menyimpannya. Field yang hanya dipakai versi Java,
  seperti `autoSudo`, ikut diekspor seperti di versi Java, tetapi tetap dibuang saat file diimpor di versi ini.
- **Dua tombol impor digabung menjadi satu tombol Impor.** Data versi Java dicari saat tombol diklik. Kalau ada, user
  memilih antara TermUL versi Java (semua host, host key, dan vault) atau file profil `.json`, seperti menu impor di versi
  Java. Kalau tidak ada, pemilih file langsung dibuka. Sebelumnya tombol "Impor dari Java" muncul sendiri berdasarkan
  pengecekan saat aplikasi dibuka.
- **Pengaturan pindah ke dialog** (tombol Pengaturan atau `Ctrl+,`), bukan lagi baris di atas terminal yang menggeser
  isinya. Isinya dibagi per kategori: Tampilan, Terminal, Keamanan, dan Umum, dan setiap pengaturan punya penjelasan
  singkat. Pengaturan baru cukup ditambah sebagai baris di salah satu kategori, atau sebagai kategori baru. Perubahan tetap
  langsung dipakai dan disimpan, tanpa tombol Simpan.
- **Dialog password dan pertanyaan Ya/Tidak mengikuti warna tema.** Latar, teks, kolom, tombol, dan judul window memakai
  warna tema aktif; kolomnya bergaris aksen saat difokus, dan tombol "Ya" di pertanyaan berisiko bergaris merah. Dialog
  tetap native, dan warna yang membuat teks sulit dibaca diganti warna bawaan. Alasannya di ADR 0008. Tombol di aplikasi
  juga memakai sudut yang sama dengan kolom isian.
- **Kolom isian lebih tinggi dan sudutnya lebih tajam, dan daftar dropdown digambar sendiri.** Kolom 6 px lebih tinggi
  dari tombol; tombol yang sebaris dengan kolom ikut setinggi kolomnya. Radius kolom setengah dari radius tema. Daftar
  pilihan dropdown memakai `appearance: base-select` (WebView2 135 ke atas), jadi warnanya ikut tema dan pilihan aktif
  ditandai seperti baris terpilih di daftar host. Di WebView2 yang lebih lama dropdown kembali ke daftar bawaan Windows.
  Tombol yang hanya berisi ikon dibuat 1,4 kali lebih lebar dari tingginya supaya tidak terlihat bantet.
- **Tooltip buatan sendiri, menggantikan atribut `title`.** Tooltip bawaan WebView2 baru muncul setelah jeda yang lama dan
  tidak bisa diatur, jadi sering tidak tampil kalau mouse hanya lewat sebentar. Sekarang tooltip muncul setelah 300 ms,
  langsung muncul saat pindah ke tombol sebelahnya, tampil juga saat tombol difokus dengan keyboard, dan tetap di atas
  dialog. Tombol password di form host juga menjadi tombol ikon (pensil dan hapus) dengan tooltip.
- **Ikon di tombol dan menu, dengan dua paket yang bisa dipilih di Pengaturan**: Termul Line (garis tipis, bawaan) dan
  Termul Flat (berwarna). Ikonnya disalin dari prototyper `termul-icon-pack`, jadi bisa disamakan lagi kalau paketnya
  berubah. Warna kedua Termul Line memakai kuning icon aplikasi (`#f0b34a`); di tema terang dipakai versi yang lebih gelap
  (`#b07410`) supaya tetap terbaca. Tombol Pengaturan, Log, dan vault di panel host menjadi tombol ikon dengan tooltip,
  supaya tetap muat satu baris.
- **Semua pesan aplikasi tampil sebagai notifikasi.** Sebelumnya hanya koneksi yang gagal; hasil impor, hasil simpan, dan error
  lain masih di baris bawah, dan "Koneksi ditutup" ditulis di terminal. Pesan biasa dan kegagalan dibedakan warnanya.
  Masalah di file tema dan lokasi salinan tema tidak hilang sendiri. Yang tetap di tempatnya: kesalahan isian di form dan
  dialog grup, serta hasil Tes, karena menyangkut isi yang sedang dilihat.
- **Impor profil dari file**, yaitu file Ekspor versi Java atau sebuah `profiles.json`. Yang diambil hanya daftar host beserta
  grup dan favoritnya; host dengan id yang sama tidak diubah. Field yang belum dikenal seperti auto-sudo dibuang, karena
  file-nya bisa berasal dari orang lain. Tombol "Impor dari Java", yang mengambil semuanya termasuk host key dan vault,
  sekarang hanya tampil kalau data versi Java ada di PC.
- **Font window dan ukurannya bisa dipilih di Pengaturan**, atau tetap mengikuti tema. Font terminal sekarang juga dipilih
  dari daftar font monospace yang terpasang, bukan diketik. Daftarnya dibaca lewat DirectWrite, sama dengan WebView2, supaya
  nama yang ditawarkan dikenali di CSS.
- **Tombol Tes di pengelola host**, seperti versi Java: mencoba login ke host yang dipilih, menampilkan hasil setiap
  langkahnya, lalu langsung menutup koneksi. Aturannya ada di ADR 0007. Beda dengan versi Java, isi form yang belum
  disimpan belum bisa dites.
- **Form tambah dan edit host pindah ke panel kanan pengelola host**, bukan lagi dialog terpisah, seperti versi Java. Tombol
  Tambah dan Edit di panel host membuka pengelola dengan form itu. Isian yang belum disimpan ditanyakan dulu sebelum
  dibuang. Tombol Hapus di form hilang, karena sudah ada di panel detail.
- **Pengelola host** (`Ctrl+Shift+H` atau tombol "Kelola host"), mengikuti Profile manager versi Java: favorit,
  terakhir dipakai, pencarian, detail dengan perintah `ssh`-nya, duplikat, urutan, dan aksi untuk banyak host sekaligus.
  Grup bisa ditambah, diganti nama, diurutkan, dan dihapus; host di grup yang dihapus tidak ikut terhapus. Bedanya dengan
  versi Java: jump host yang masih dipakai host lain tidak bisa dihapus, dan password tidak ikut disalin saat duplikat.
- **UI siap untuk banyak bahasa** (ADR 0006). Bahasa Indonesia dan Inggris bisa dipilih di Pengaturan. Pesan error dan
  dialog native dari Rust masih berbahasa Indonesia.
- **Unit test untuk UI dengan Vitest**, dijalankan juga di CI. Isinya logika yang paling mudah salah: kapan paste perlu
  dikonfirmasi, pencarian dan pemilihan host, penggabungan log, dan kelengkapan terjemahan.
- **Password bisa diisi saat menambah host**, tidak perlu lagi menyimpan host lalu membukanya lewat Edit. Bagian password
  juga pindah ke bawah pilihan Login, karena di ujung form mudah terlewat. Password tetap diketik di dialog native
  (ADR 0005).
- **Koneksi yang gagal atau terputus tampil sebagai notifikasi**, bukan lagi teks di terminal. Pesannya singkat dan
  punya tombol "Lihat log"; pesan teknis dari OS hanya ada di log. Notifikasinya hilang sendiri setelah 8 detik dengan
  progress bar, yang berhenti selama kursor di atasnya. Notifikasi tab di belakang menunggu sampai tab-nya dibuka, dan
  peringatan host key berubah menunggu sampai ditutup, supaya keduanya tidak terlewat. Status "Menyambung" juga pindah
  dari isi terminal ke pojok kanan bawah.
- **Panel Log di aplikasi**, dibuka lewat tombol "Log" di panel host, supaya masalah koneksi bisa diperiksa tanpa mencari
  file-nya. Isinya log aplikasi yang sama dengan `termul.log` (maksimal 1.000 catatan terakhir, termasuk dari sebelum
  aplikasi dibuka ulang), bertambah langsung, bisa disaring dan dicari, dan memakai waktu lokal. Isi terminal tetap tidak
  dicatat. Satu catatan dibatasi 2.000 karakter, karena pesannya bisa memuat teks dari server.
- **Perbaikan: sesi SSH tertinggal saat tab ditutup ketika server tidak membaca input**, misalnya setelah paste beberapa MB
  ke program yang tidak membacanya. Task tab tertahan di pengiriman input dan tidak melihat tab ditutup. Sekarang penutupan
  punya sinyal sendiri. Diuji lewat aplikasi ke container; belum ada test otomatis di repo untuk keadaan ini.

## 2026-12-07

- **Tema mengatur bentuk komponen, bukan hanya warna.** Bentuk tab, tombol, kolom, kerapatan, bayangan, garis, dan font bisa
  dipilih dari file tema. Ada preset Bootstrap, IBM Carbon, dan Neobrutalism, masing-masing terang dan gelap. Alasannya:
  permintaan user; plan hanya menyebut tema gelap dan terang. Batasannya ada di ADR 0002, panduannya di `TEMA.md`.
- **Tema sendiri lewat file JSON**, dan perubahan filenya langsung terlihat tanpa restart. Formatnya sama dengan versi Java,
  jadi 28 tema versi Java ikut dibawa.
- **Font IBM Plex Sans ikut dibundel** (lisensi OFL) untuk preset Carbon, karena CSP melarang memuat font dari internet.
- **Lisensi ISC diizinkan di `deny.toml`.** Dipakai `ring`, yang dibawa `russh`. Sama permisifnya dengan MIT.
