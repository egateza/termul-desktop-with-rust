import type { IconPack } from "./icons";
import { Channel, invoke } from "@tauri-apps/api/core";

// Satu-satunya pintu ke Rust. Tipe di sini harus sama dengan src-tauri/src/.

export interface AppInfo {
  version: string;
  configDir: string;
  /** Pertama kali dibuka setelah versinya naik. */
  updated: boolean;
}

export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

export interface Release {
  version: string;
  /** Markdown; lihat `releaseNotes.ts`. */
  notes: string;
  /** ISO 8601. */
  date: string | null;
  /** Rilis uji (Pre-release di GitHub). */
  test: boolean;
}

/** Rilis di GitHub yang lebih baru, terbaru di depan. Kosong = sudah versi terbaru. */
export function checkUpdate(): Promise<Release[]> {
  return invoke<Release[]>("update_check");
}

/** Halaman rilis di browser bawaan. Alamatnya disusun Rust. */
export function openReleasePage(version: string): Promise<void> {
  return invoke("update_open_page", { version });
}

export type InstallEvent = { kind: "downloading"; done: number; total: number | null } | { kind: "installing" };

/**
 * Mengunduh dan memasang update `version` setelah tanda tangannya diperiksa Rust. Kalau berhasil, TermUL ditutup dan
 * dibuka lagi oleh installer, jadi Promise-nya hanya selesai kalau gagal.
 */
export function installUpdate(version: string, onProgress: (event: InstallEvent) => void): Promise<void> {
  return invoke("update_install", { version, onProgress: new Channel<InstallEvent>(onProgress) });
}

export type MaxButtonLook = "normal" | "hover" | "pressed";
export type WindowUiEvent =
  | { kind: "maximized"; value: boolean }
  | { kind: "maxButton"; value: MaxButtonLook }
  | { kind: "fileDrag"; value: FileDrag }
  /** Tombol tutup, Alt+F4, atau taskbar: tanyakan dulu, lalu tutup dengan `windowAction("quit")`. */
  | { kind: "closeRequested" };
/** File dari aplikasi lain di atas window, dalam piksel fisik. Path-nya tetap di Rust; `token` mewakilinya. */
export type FileDrag =
  | { kind: "over"; x: number; y: number }
  | { kind: "dropped"; x: number; y: number; token: number }
  | { kind: "left" };
/** `close` sama dengan tombol tutup dan ditanyakan dulu; `quit` dipakai setelah user setuju. */
export type WindowAction = "minimize" | "toggleMaximize" | "close" | "quit" | "startDrag";
export type Backdrop = "none" | "blur" | "acrylic" | "mica";

/** Menampilkan window. Hasilnya milidetik sejak proses mulai. */
export function windowReady(onEvent: (event: WindowUiEvent) => void): Promise<number> {
  return invoke<number>("window_ready", { onEvent: new Channel<WindowUiEvent>(onEvent) });
}

export function windowAction(action: WindowAction): Promise<void> {
  return invoke("window_action", { action });
}

/** Area dalam piksel CSS; dikonversi ke piksel fisik di sini. */
export function setMaxButtonBounds(rect: DOMRect): Promise<void> {
  const scale = window.devicePixelRatio;
  return invoke("window_max_button_bounds", {
    x: Math.round(rect.x * scale),
    y: Math.round(rect.y * scale),
    width: Math.round(rect.width * scale),
    height: Math.round(rect.height * scale),
  });
}

export function setBackdrop(backdrop: Backdrop): Promise<void> {
  return invoke("window_backdrop", { backdrop });
}

export interface UiPalette {
  accent: string | null;
  background: string | null;
  foreground: string | null;
  selection: string | null;
  border: string | null;
  surface: string | null;
  secondary: string | null;
  danger: string | null;
  radius: number | null;
}

export interface ThemeStyle {
  preset: "termul" | "bootstrap" | "carbon" | "neobrutalism";
  tabs: "pill" | "underline" | "folder" | "block" | null;
  buttons: "outline" | "solid" | "soft" | null;
  fields: "box" | "underline" | null;
  density: "compact" | "normal" | "spacious" | null;
  shadow: "none" | "soft" | "hard" | null;
  borderWidth: number | null;
  font: string | null;
  weight: "normal" | "medium" | "bold" | null;
}

export interface Theme {
  id: string;
  name: string;
  base: "dark" | "light";
  ui: UiPalette;
  style: ThemeStyle;
  terminal: {
    background: string;
    foreground: string;
    selection: string;
    cursor: string | null;
    ansi: string[];
  };
  custom: boolean;
}

export interface ThemeProblem {
  file: string;
  message: string;
}

export interface ThemeCatalog {
  themes: Theme[];
  problems: ThemeProblem[];
}

export interface ThemeState {
  catalog: ThemeCatalog;
  selected: string;
  defaultId: string;
}

export function setWindowBase(scheme: Theme["base"]): Promise<void> {
  return invoke("window_color_scheme", { scheme });
}

/** Warna `#RRGGBB` untuk dialog native. Rust menolak warna yang teksnya sulit dibaca. */
export interface DialogColors {
  dark: boolean;
  background: string;
  foreground: string;
  field: string;
  border: string;
  accent: string;
  onAccent: string;
  danger: string;
  radius: number;
}

export function setDialogColors(colors: DialogColors): Promise<void> {
  return invoke("dialog_colors", { colors });
}

/** `onChange` dipanggil setiap kali file di folder tema berubah. */
export function themeState(onChange: (catalog: ThemeCatalog) => void): Promise<ThemeState> {
  return invoke<ThemeState>("theme_state", { onChange: new Channel<ThemeCatalog>(onChange) });
}

export function selectTheme(id: string): Promise<void> {
  return invoke("theme_select", { id });
}

export function duplicateTheme(
  id: string,
): Promise<{ id: string; path: string; catalog: ThemeCatalog }> {
  return invoke("theme_duplicate", { id });
}

/** Profil host tanpa secret: password dan passphrase diminta Rust lewat dialog native. */
export interface HostInput {
  name: string;
  /** Path seperti `Produksi/Backend`. */
  group: string;
  host: string;
  port: number;
  /** Kalau `userId` terisi, diganti Rust dengan username profil user itu. */
  username: string;
  /** Profil user yang username dan password-nya dipakai host ini. */
  userId?: string | null;
  /** Selain SSH hanya membuka panel file, login dengan password (ADR 0018). */
  protocol: "SSH" | "FTPS" | "FTPS_IMPLICIT" | "FTP";
  /** `AGENT` = key default di ~/.ssh, lalu password. */
  authMethod: "KEY" | "AGENT" | "PASSWORD";
  privateKeyPath: string | null;
  jumpHostId: string | null;
  environment: "PROD" | "STAGING" | "DEV" | "NONE";
  initialDirectory: string | null;
  notes: string | null;
  /** `null` = mengikuti environment. */
  sensitive: boolean | null;
}

/** OS server hasil deteksi, dari `/etc/os-release`. Isinya dari server, sudah dibersihkan di Rust. */
export interface OsInfo {
  id: string;
  versionId?: string;
  prettyName?: string;
  /** Distro induknya, misalnya `["ubuntu", "debian"]` untuk Linux Mint. */
  idLike?: string[];
}

export interface Host extends HostInput {
  id: string;
  /** Tidak ada kalau belum pernah terdeteksi. */
  os?: OsInfo;
  /** Keputusan akhir dari `sensitive` dan `environment`. */
  guarded: boolean;
}

/** Username yang dipakai bersama oleh beberapa host. Password-nya di vault dengan id ini. */
export interface UserProfile {
  id: string;
  name: string;
  username: string;
}

export interface HostGroup {
  name: string;
  hosts: Host[];
}

export interface HostList {
  /** Termasuk grup yang kosong. `name` kosong = tanpa grup. */
  groups: HostGroup[];
  favorites: string[];
  /** Yang terakhir dipakai di depan. */
  recent: string[];
  users: UserProfile[];
}

/** Sama dengan `Change` di termul-core. */
export type HostChange =
  | { kind: "setFavorite"; id: string; favorite: boolean }
  | { kind: "duplicate"; id: string; copy: string; name: string }
  | { kind: "moveHosts"; ids: string[]; group: string }
  | { kind: "orderHosts"; ids: string[] }
  | { kind: "addGroup"; group: string }
  | { kind: "renameGroup"; group: string; name: string }
  | { kind: "deleteGroup"; group: string }
  | { kind: "shiftGroup"; group: string; up: boolean };

export interface ImportReport {
  added: number;
  existing: number;
  skipped: { name: string; reason: string }[];
}

export interface ImportResult {
  list: HostList;
  hosts: ImportReport;
  keysAdded: number;
  keysSkipped: number;
}

export function listHosts(): Promise<HostList> {
  return invoke("host_list");
}

export function changeHosts(change: HostChange): Promise<HostList> {
  return invoke("host_change", { change });
}

export interface SaveResult {
  list: HostList;
  /** Host atau profil user-nya tersimpan, tetapi password yang diisi bersamanya tidak. */
  secretsProblem: string | null;
}

/**
 * Tanpa `id` berarti host baru, dengan password yang sudah diisi lewat `draftSecret(draft, …)`. `null` kalau user
 * membatalkan, misalnya di konfirmasi FTP tanpa enkripsi.
 */
export function saveHost(host: HostInput | Host, draft: string): Promise<SaveResult | null> {
  return invoke("host_save", { host, draft });
}

/**
 * Profil sementara untuk Quick connect: tidak masuk daftar host, file profil, atau vault, dan hilang saat tab
 * terakhirnya ditutup. `null` kalau user membatalkan, misalnya di konfirmasi FTP tanpa enkripsi.
 */
export function quickConnect(host: HostInput): Promise<Host | null> {
  return invoke("host_quick_connect", { host });
}

/** Semuanya, atau tidak satu pun. */
export function deleteHosts(ids: string[]): Promise<HostList> {
  return invoke("host_delete", { ids });
}

/** Menambah, atau mengganti yang id-nya sama. Password profil baru diisi dulu lewat `draftSecret(user.id, …)`. */
export function saveUser(user: UserProfile): Promise<SaveResult> {
  return invoke("user_save", { user });
}

/** Password-nya di vault ikut dihapus. Host yang memakainya tetap ada dengan username yang sama. */
export function deleteUser(id: string): Promise<HostList> {
  return invoke("user_delete", { id });
}

/** Versi Java pernah dipakai di PC ini. */
export function javaFound(): Promise<boolean> {
  return invoke("host_java_found");
}

/** Host dan host key dari versi Java. Vault-nya lewat `importVault`. */
export function importHosts(): Promise<ImportResult> {
  return invoke("host_import");
}

/** Hanya daftar host, dari file yang dipilih user di dialog native. `null` kalau dibatalkan. */
export function importHostFile(): Promise<{ list: HostList; hosts: ImportReport } | null> {
  return invoke("host_import_file");
}

/** Isi file Ekspor untuk `ids`, sama dengan file Ekspor versi Java. Tidak berisi secret. */
export function exportPreview(ids: string[]): Promise<string> {
  return invoke("host_export_preview", { ids });
}

/** Menyimpan file Ekspor lewat dialog "Simpan sebagai" OS. `null` kalau dibatalkan. */
export function exportHosts(ids: string[]): Promise<{ path: string; count: number } | null> {
  return invoke("host_export", { ids });
}

/** `missing` = versi Java tidak punya vault, `kept` = user memilih vault yang sekarang. */
export type VaultImport = "missing" | "imported" | "unchanged" | "kept";

/** Menyalin vault versi Java tanpa membukanya. */
export function importVault(): Promise<VaultImport> {
  return invoke("vault_import");
}

export interface VaultStatus {
  exists: boolean;
  unlocked: boolean;
  /** Dikunci lewat tombol, jadi "Ingat di PC ini" tidak dipakai sampai user membukanya lagi. */
  lockedByUser: boolean;
  remembered: boolean;
  canRemember: boolean;
}

/** `onChange` dipanggil setiap kali vault dibuka, dikunci, atau diganti. */
export function vaultState(onChange: (status: VaultStatus) => void): Promise<VaultStatus> {
  return invoke("vault_state", { onChange: new Channel<VaultStatus>(onChange) });
}

export function lockVault(): Promise<void> {
  return invoke("vault_lock");
}

export function unlockVault(): Promise<void> {
  return invoke("vault_unlock");
}

export function rememberVault(remember: boolean): Promise<void> {
  return invoke("vault_remember", { remember });
}

export interface KnownHost {
  /** Isi barisnya, sekaligus identitasnya untuk `removeKnownHosts`. */
  line: string;
  /** Nama atau pola host. `null` kalau di-hash. */
  hosts: string | null;
  /** `@revoked` atau `@cert-authority`. */
  marker: string | null;
  algorithm: string;
  fingerprint: string;
}

/** Dengan `host`, hanya yang berlaku untuk host itu. */
export function listKnownHosts(host: string | null): Promise<KnownHost[]> {
  return invoke("known_host_list", { host });
}

/** Konfirmasinya dialog native. Hasilnya jumlah yang dihapus, atau `null` kalau dibatalkan. */
export function removeKnownHosts(lines: string[]): Promise<number | null> {
  return invoke("known_host_remove", { lines });
}

/** Konfirmasinya dialog native. `false` kalau dibatalkan atau belum ada sertifikat yang dipercaya. */
export function forgetFtpsCertificate(id: string): Promise<boolean> {
  return invoke("ftps_forget", { id });
}

export function openKnownHostsFolder(): Promise<void> {
  return invoke("known_host_open_folder");
}

export interface ReachedHost {
  address: string;
  millis: number;
}

/** Dikirim selama tes berjalan: rutenya dulu, lalu setiap server yang tercapai. */
export type HostTestProgress = { kind: "route"; hops: string[] } | ({ kind: "reached" } & ReachedHost);

export interface HostTestResult {
  /** Server yang tercapai dengan host key yang cocok, mulai dari jump host terjauh. */
  reached: ReachedHost[];
  outcome:
    | { kind: "signedIn"; password: boolean }
    | { kind: "newHostKey"; host: string; fingerprint: string }
    | { kind: "secretMissing"; address: string }
    | { kind: "failed"; stage: "connect" | "hostKey" | "login"; message: string };
}

/** Login tanpa membuka shell, lalu koneksinya langsung ditutup. Password hanya diambil Rust dari vault. */
export function testHost(
  host: string,
  onProgress: (progress: HostTestProgress) => void,
): Promise<HostTestResult> {
  return invoke("host_test", { host, progress: new Channel<HostTestProgress>(onProgress) });
}

export function stopHostTest(host: string): Promise<void> {
  return invoke("host_test_stop", { host });
}

export type SecretKind = "login" | "passphrase" | "sudo" | "root";
/** Password yang bisa dikirim ke terminal. */
export type InjectKind = Exclude<SecretKind, "passphrase">;
/** Password yang diminta prompt di terminal. */
export type PromptKind = "sudo" | "root";

export interface InjectChoice {
  kind: InjectKind;
  /** `null` = password milik host di tab itu. */
  user: UserProfile | null;
}

/** `host` boleh juga id profil user. Hanya jenisnya. Isi secret diketik di dialog native dan tidak pernah sampai ke sini. */
export function listSecrets(host: string): Promise<SecretKind[]> {
  return invoke("secret_list", { host });
}

export function storeSecret(host: string, kind: SecretKind): Promise<void> {
  return invoke("secret_store", { host, kind });
}

/**
 * Mengisi password untuk host atau profil user yang belum disimpan. Isinya menunggu di Rust sampai `saveHost` atau
 * `saveUser`. `false` kalau user
 * membatalkan.
 */
export function draftSecret(draft: string, kind: SecretKind): Promise<boolean> {
  return invoke("secret_draft", { draft, kind });
}

/** `null` = semuanya. */
export function discardDraft(draft: string, kind: SecretKind | null): Promise<void> {
  return invoke("secret_draft_discard", { draft, kind });
}

export function removeSecret(host: string, kind: SecretKind): Promise<void> {
  return invoke("secret_remove", { host, kind });
}

export interface RemoteEntry {
  /** Nama dari server; tampilkan lewat `printable`. */
  name: string;
  /** Untuk symlink, jenis dan ukuran tujuannya. `other` = device, socket, atau symlink yang putus. */
  kind: "file" | "directory" | "other";
  link: boolean;
  size: number;
  /** Detik sejak 1970. */
  modified: number | null;
  /** Bit izin, misalnya 0o644. */
  mode: number | null;
  owner: string;
  group: string;
}

export interface RemoteFolder {
  /** Absolut. */
  path: string;
  entries: RemoteEntry[];
  /** Isinya terlalu banyak, jadi tidak semuanya ada di `entries`. */
  truncated: boolean;
}

/** `null` = folder awal dari profil, atau folder home. */
export function listFolder(tab: number, path: string | null): Promise<RemoteFolder> {
  return invoke("sftp_list", { id: tab, path });
}

export type TransferProgress =
  | { kind: "waiting" }
  | { kind: "preparing" }
  | { kind: "copying"; done: number; total: number }
  | { kind: "deleting"; done: number };

export interface CopyResult {
  files: number;
  bytes: number;
  folder: string;
  /** Yang tidak ikut, untuk upload bisa dengan alasannya. Bisa lebih pendek dari `skippedCount`. */
  skipped: string[];
  skippedCount: number;
}

/** Folder lokalnya dipilih user di dialog native. Progres pertama dikirim setelah itu. `null` kalau dibatalkan. */
export function downloadFiles(
  tab: number,
  transfer: number,
  paths: string[],
  onProgress: (progress: TransferProgress) => void,
  /** Folder di PC dari panel PC. Tanpa ini, folder dipilih lewat dialog native. */
  target?: string,
): Promise<CopyResult | null> {
  return invoke("sftp_download", {
    id: tab,
    transfer,
    paths,
    target: target ?? null,
    onProgress: new Channel<TransferProgress>(onProgress),
  });
}

export interface LocalEntry {
  name: string;
  kind: "file" | "directory" | "other";
  link: boolean;
  hidden: boolean;
  size: number;
  /** Detik sejak 1970. */
  modified: number | null;
}

export interface LocalFolder {
  path: string;
  entries: LocalEntry[];
  /** Folder data TermUL atau ~/.ssh: isinya tidak ditampilkan. */
  protected: boolean;
  truncated: boolean;
}

/** Tanpa `path`: folder yang terakhir dibuka, atau folder home. */
export function listLocal(path: string | null): Promise<LocalFolder> {
  return invoke("local_list", { path });
}

export function localDrives(): Promise<string[]> {
  return invoke("local_drives");
}

/** Untuk diedit: program bawaan Windows kalau aman, editor untuk teks yang dijalankan Windows, biner seperti .exe ditolak. */
export function openLocal(path: string): Promise<void> {
  return invoke("local_open", { path });
}

export function revealLocal(path: string): Promise<void> {
  return invoke("local_reveal", { path });
}

export function changeLocal(
  change: { kind: "makeDirectory"; directory: string; name: string } | { kind: "rename"; path: string; name: string },
): Promise<void> {
  return invoke("local_change", { change });
}

/** Dikonfirmasi Rust lewat dialog native, lalu dipindah ke Recycle Bin. `false` kalau dibatalkan. */
export function deleteLocal(paths: string[]): Promise<boolean> {
  return invoke("local_delete", { paths });
}

/** `files` dan `folder` membuka dialog native. `dropped` memakai file yang baru dijatuhkan user ke window. */
export type UploadSource =
  | { kind: "files" }
  | { kind: "folder" }
  | { kind: "dropped"; token: number }
  /** Dari panel PC. */
  | { kind: "local"; paths: string[] };

/** Menimpa file di server dikonfirmasi Rust lewat dialog native. `null` kalau dibatalkan. */
export function uploadFiles(
  tab: number,
  transfer: number,
  directory: string,
  source: UploadSource,
  onProgress: (progress: TransferProgress) => void,
): Promise<CopyResult | null> {
  return invoke("sftp_upload", {
    id: tab,
    transfer,
    directory,
    source,
    onProgress: new Channel<TransferProgress>(onProgress),
  });
}

/**
 * Salin antar-server: `paths` di tab `tab` langsung ke folder `directory` di tab `target`. Rust menanyakannya lewat dialog
 * native, juga sebelum menimpa. `null` kalau dibatalkan.
 */
export function copyFiles(
  tab: number,
  transfer: number,
  paths: string[],
  target: number,
  directory: string,
  onProgress: (progress: TransferProgress) => void,
): Promise<CopyResult | null> {
  return invoke("sftp_copy", {
    id: tab,
    transfer,
    paths,
    target,
    directory,
    onProgress: new Channel<TransferProgress>(onProgress),
  });
}

/** Dikonfirmasi Rust lewat dialog native. Hasilnya jumlah yang dihapus, termasuk isi folder. `null` kalau dibatalkan. */
export function deleteFiles(
  tab: number,
  transfer: number,
  paths: string[],
  onProgress: (progress: TransferProgress) => void,
): Promise<number | null> {
  return invoke("sftp_delete", {
    id: tab,
    transfer,
    paths,
    onProgress: new Channel<TransferProgress>(onProgress),
  });
}

export type FileChange =
  | { kind: "makeDirectory"; directory: string; name: string }
  | { kind: "rename"; path: string; name: string }
  | { kind: "setMode"; paths: string[]; mode: number };

/** Tidak pernah menimpa: nama yang sudah dipakai ditolak. */
export function changeFiles(tab: number, change: FileChange): Promise<void> {
  return invoke("sftp_change", { id: tab, change });
}

/** `auto`: gambar, dokumen, dan sejenisnya dilihat; file teks diedit. */
export type OpenHow = "auto" | "edit" | "view" | "root";
/** `readOnly`: diminta untuk diedit, tetapi user yang login tidak bisa menyimpannya. */
export type Opened = "edit" | "view" | "readOnly";

/** Membuka file server di aplikasi lokal yang dipilih Rust. `null` kalau dibatalkan lewat `cancelTransfer`. */
/** Dari "Buka dengan": program dari `listOpenWith`, atau program lain yang dipilih di dialog native. */
export type OpenWithChoice = { kind: "program"; id: string } | { kind: "editor"; name: string } | { kind: "other" };

export function openRemoteFile(
  tab: number,
  transfer: number,
  path: string,
  how: OpenHow,
  onProgress: (progress: TransferProgress) => void,
  choice?: { with: OpenWithChoice; always: boolean },
): Promise<Opened | null> {
  return invoke("edit_open", {
    id: tab,
    transfer,
    path,
    how,
    with: choice?.with ?? null,
    always: choice?.always ?? false,
    onProgress: new Channel<TransferProgress>(onProgress),
  });
}

export interface OpenWithList {
  programs: { id: string; label: string }[];
  /** Nama editor dari daftar user. */
  editors: string[];
  /** Id program yang dipilih untuk jenis ini. */
  chosen: string | null;
  /** Windows tidak merekomendasikan apa pun untuk jenis ini, jadi daftarnya untuk file teks. */
  textEditors: boolean;
}

/** Program yang direkomendasikan Windows untuk ekstensi ini, tanpa penjalan script. */
export function listOpenWith(extension: string): Promise<OpenWithList> {
  return invoke("open_with_list", { extension });
}

/** PNG. Kosong kalau tidak ada. */
export function loadOpenWithIcon(extension: string, id: string): Promise<ArrayBuffer> {
  return invoke("open_with_icon", { extension, id });
}

export interface ProgramDefault {
  extension: string;
  label: string;
}

export function programDefaults(): Promise<ProgramDefault[]> {
  return invoke("program_defaults");
}

export function removeProgramDefault(extension: string): Promise<ProgramDefault[]> {
  return invoke("program_default_remove", { extension });
}

export interface EditRow {
  id: number;
  /** Profil host-nya. */
  host: string;
  address: string;
  path: string;
  status: "editing" | "uploading" | "failed";
  message: string | null;
  /** Milidetik sejak 1970. */
  uploaded: number | null;
  /** Dipasang lewat sudo. */
  root: boolean;
  /** Kemajuan upload yang sedang berjalan. Lewat sudo, `done` mencapai `total` sebelum script sudo memasangnya. */
  sent: { done: number; total: number } | null;
}

export type EditEvent =
  | { kind: "changed"; edits: EditRow[] }
  | { kind: "uploaded"; host: string; path: string; lineEndings: boolean; backup: string | null }
  | { kind: "failed"; path: string; message: string };

export function listEdits(onEvent: (event: EditEvent) => void): Promise<EditRow[]> {
  return invoke("edit_list", { onEvent: new Channel<EditEvent>(onEvent) });
}

export type EditAction = "reopen" | "upload" | "viewServer" | "openFolder" | "finish";

/** `finish` dengan perubahan yang belum terunggah dikonfirmasi Rust lewat dialog native. */
export function actOnEdit(edit: number, action: EditAction): Promise<void> {
  return invoke("edit_act", { edit, action });
}

export interface ValidationHook {
  /** Path absolut; `**` apa saja, `*` satu bagian path. */
  pattern: string;
  command: string;
}

/** Hanya untuk ditampilkan: berjalan sebagai root, jadi hanya bisa diubah di config.json. */
export function validationHooks(): Promise<ValidationHook[]> {
  return invoke("validation_hooks");
}

export function openConfigFolder(): Promise<void> {
  return invoke("config_open_folder");
}

export interface EditorEntry {
  name: string;
  /** Path program, dari `pickEditorProgram`. */
  program: string;
  /** Argumen tambahan; `{file}` diganti path file. Kosong = hanya path file. */
  arguments: string;
  /** Pola nama file dipisah `;`, misalnya `*.php;*.html`. `*.*` = semua. */
  mask: string;
}

export interface EditorList {
  editors: EditorEntry[];
  /** Dipakai kalau daftar kosong atau tidak ada yang cocok. */
  found: string | null;
}

export function listEditors(): Promise<EditorList> {
  return invoke("editor_list");
}

/** Lewat dialog native. `null` kalau dibatalkan. */
export function pickEditorProgram(): Promise<string | null> {
  return invoke("editor_pick_program");
}

/** Program dan argumen yang baru disetujui lagi lewat dialog native sebelum disimpan. */
export function saveEditors(editors: EditorEntry[]): Promise<EditorList> {
  return invoke("editor_save", { editors });
}

/** PNG ikon program yang dikaitkan Windows dengan ekstensi ini. Kosong kalau tidak ada. */
export function loadFileIcon(extension: string, openWith: Settings["openWith"]): Promise<ArrayBuffer> {
  return invoke("file_icon", { extension, openWith });
}

export interface HostBookmarks {
  host: string[];
  shared: string[];
}

export function listBookmarks(host: string): Promise<HostBookmarks> {
  return invoke("bookmark_list", { host });
}

/** Mengganti daftar milik `host`, atau daftar bersama kalau `shared`. */
export function saveBookmarks(host: string, shared: boolean, paths: string[]): Promise<HostBookmarks> {
  return invoke("bookmark_save", { host, shared, paths });
}

export function cancelTransfer(tab: number, transfer: number): Promise<void> {
  return invoke("sftp_cancel", { id: tab, transfer });
}

export interface Settings {
  /** Font terminal. Kosong = font bawaan. */
  font: string;
  fontSize: number;
  /** Font di luar terminal. Kosong = mengikuti tema. */
  uiFont: string;
  /** `null` = mengikuti tema. */
  uiFontSize: number | null;
  scrollback: number;
  backdrop: Backdrop;
  /** Persen. */
  opacity: number;
  /** Tag dari `LANGUAGES` di i18n. */
  language: string;
  icons: IconPack;
  /** Grup di panel host yang ditutup, misalnya `group:Produksi/Data`. */
  collapsedGroups: string[];
  /**
   * Host dan terminal lokal yang dinonaktifkan: tidak tampil di panel host, tetapi tetap ada di Kelola host. Isinya id
   * host, atau `shell:<key>` untuk terminal lokal (lihat `shellKey` di hosts.ts).
   */
  disabledHosts: string[];
  /** Shortcut yang diganti user, per aksi di `shortcuts.ts`. Kosong = dimatikan. */
  shortcuts: Record<string, string>;
  /** Aksi yang shortcut-nya dinonaktifkan; kombinasinya tetap di `shortcuts` atau bawaan. */
  disabledShortcuts: string[];
  /** Tombol snippet mengambang di atas terminal. */
  snippetButton: boolean;
  /** Sudut tombol snippet, sama untuk semua tab. */
  snippetCorner: SnippetCorner;
  /** Bunyi sistem saat server mengirim bell. */
  bellSound: boolean;
  /** Window bergetar saat server mengirim bell. */
  bellShake: boolean;
  /** Gambar di belakang teks terminal. */
  terminalImage: TerminalImageKind;
  /** Path file untuk `terminalImage` "file". */
  terminalImagePath: string;
  /** Seberapa jelas gambar terlihat di atas warna latar terminal, persen. */
  terminalImageVisibility: number;
  /** Persen; 0 = tajam. */
  terminalImageBlur: number;
  /** Memeriksa rilis baru di latar belakang. */
  autoUpdateCheck: boolean;
  /** Piksel. */
  filePanelWidth: number;
  /** `system`: program yang dikaitkan Windows; jenis file yang dijalankan Windows tetap dibuka dengan editor. */
  openWith: "system" | "editor";
  /** Kolom panel file selain nama; lihat `FILE_COLUMNS`. */
  fileColumns: string[];
  /** Panel PC di samping panel server. */
  fileLocalPanel: boolean;
  /** Panel host di kiri dilipat. */
  sidebarHidden: boolean;
  /** `theme`: gaya dari tema. Lainnya sama dengan gaya tab di versi Java. */
  tabStyle: TabStyle;
}

export const SNIPPET_CORNERS = ["top-left", "top-right", "bottom-left", "bottom-right"] as const;
export type SnippetCorner = (typeof SNIPPET_CORNERS)[number];

export const TAB_STYLES = [
  "theme",
  "card",
  "underlined",
  "topline",
  "pill",
  "indicator",
  "solid",
  "browser",
  "powerline",
] as const;
export type TabStyle = (typeof TAB_STYLES)[number];

export type TerminalImageKind = "none" | "file" | "wallpaper";

/** Isi gambar latar sesuai pengaturan yang tersimpan. Kosong kalau tanpa gambar. Path-nya dibaca Rust dari config. */
export function loadTerminalImage(): Promise<ArrayBuffer> {
  return invoke("terminal_image");
}

/** Dialog "Buka file" untuk memilih gambar latar. `null` kalau dibatalkan. */
export function pickTerminalImage(): Promise<string | null> {
  return invoke("terminal_image_pick");
}

/** Bunyi sistem untuk bell terminal. Rust membatasi seberapa sering bunyinya. */
export function terminalBell(): Promise<void> {
  return invoke("terminal_bell");
}

/** Teks di clipboard (`null` kalau bukan teks), dibaca Rust supaya WebView2 tidak menanyakan izin. */
export function clipboardText(): Promise<string | null> {
  return invoke("clipboard_text");
}

/**
 * Ada dialog native dari aplikasi ini yang sedang tampil. Dipakai saat window kehilangan fokus, untuk membedakan dialog
 * sendiri dari pindah ke aplikasi lain.
 */
export function nativeDialogOpen(): Promise<boolean> {
  return invoke("native_dialog_open");
}

// --- status internet (src-tauri/src/network.rs) ---

/** `latencyMs` = lama TCP handshake ke `target`; `tried` = alamat yang dicoba, dipisah koma. */
export type NetworkStatus =
  | { kind: "online"; target: string; latencyMs: number }
  | { kind: "offline"; tried: string };

/** Satu kali pemeriksaan, paling lama sekitar 9 detik kalau semua alamat gagal. */
export function networkCheck(): Promise<NetworkStatus> {
  return invoke("network_check");
}

export function loadSettings(): Promise<Settings> {
  return invoke("settings_load");
}

/** Hasilnya nilai yang benar-benar disimpan, setelah dirapikan. */
export function saveSettings(settings: Settings): Promise<Settings> {
  return invoke("settings_save", { settings });
}

export interface Font {
  name: string;
  monospace: boolean;
}

/** Font terpasang yang bisa menampilkan teks Latin, urut abjad. */
export function listFonts(): Promise<Font[]> {
  return invoke("font_list");
}

export interface LogEntry {
  id: number;
  /** UTC, RFC 3339. */
  time: string;
  level: "ERROR" | "WARN" | "INFO" | "DEBUG";
  text: string;
}

/** Log aplikasi, bukan isi terminal. `onEntry` dipanggil untuk setiap catatan baru. */
export function logState(onEntry: (entry: LogEntry) => void): Promise<LogEntry[]> {
  return invoke("log_state", { onEntry: new Channel<LogEntry>(onEntry) });
}

export function openLogFolder(): Promise<void> {
  return invoke("log_open_folder");
}

export interface TerminalSize {
  columns: number;
  rows: number;
}

/** `lost` = koneksi yang sudah tersambung putus di tengah jalan, jadi tab menyambung ulang sendiri. */
export type TabState =
  | { kind: "connected" }
  | { kind: "ended"; notice: SessionNotice; lost: boolean }
  /** OS host baru terdeteksi dan tersimpan; daftar host perlu dimuat ulang. */
  | { kind: "os" };

/** Cara sebuah sesi berakhir. Detailnya ada di log. */
export interface SessionNotice {
  message: string;
  /** `info` = berakhir biasa atau dibatalkan. `security` tidak boleh hilang sendiri. */
  severity: "info" | "error" | "security";
}

export interface TerminalSession {
  /** Id tab di Rust. */
  readonly id: number;
  /** Terminal lokal tidak punya panel file, password tersimpan, atau sambung ulang sendiri. */
  readonly kind: "ssh" | "local";
  /** Dipanggil lagi untuk menyambung ulang setelah `ended`. */
  open(
    size: TerminalSize,
    onOutput: (data: ArrayBuffer) => void,
    onState: (state: TabState) => void,
  ): Promise<void>;
  input(data: string): Promise<void>;
  /**
   * Mengirim password tersimpan beserta Enter. Hanya untuk tombol yang ditekan user, dan tidak ada di terminal lokal:
   * secret tidak pernah dikirim ke proses lokal (Rust juga menolaknya). `false` = user membatalkan dialognya.
   */
  inject?(kind: InjectKind, user?: string): Promise<boolean>;
  /** Password tersimpan yang bisa dipilih untuk prompt itu. Hanya nama pemilik dan jenisnya. */
  injectChoices?(prompt: PromptKind): Promise<InjectChoice[]>;
  resize(size: TerminalSize): Promise<void>;
  /** Memberi tahu Rust bahwa output sebanyak ini sudah diproses. */
  ack(bytes: number): Promise<void>;
  close(): Promise<void>;
}

/** `filesOnly`: koneksi untuk panel file saja, tanpa shell (seperti "Buka SFTP saja" di versi Java). */
export function sshSession(id: number, host: string, filesOnly = false): TerminalSession {
  return {
    id,
    kind: "ssh",
    open: (size, onOutput, onState) =>
      invoke("ssh_open", {
        id,
        host,
        ...size,
        filesOnly,
        onOutput: new Channel<ArrayBuffer>(onOutput),
        onState: new Channel<TabState>(onState),
      }),
    inject: (kind, user) => invoke("ssh_inject", { id, kind, user }),
    injectChoices: (prompt) => invoke("ssh_inject_choices", { id, prompt }),
    ...tabCommands(id),
  };
}

/** Tab SSH dan terminal lokal memakai command yang sama setelah dibuka (lihat `local_term.rs`). */
function tabCommands(id: number) {
  return {
    input: (data: string): Promise<void> => invoke("ssh_input", { id, data }),
    resize: (size: TerminalSize): Promise<void> => invoke("ssh_resize", { id, ...size }),
    ack: (bytes: number): Promise<void> => invoke("ssh_ack", { id, bytes }),
    close: (): Promise<void> => invoke("ssh_close", { id }),
  };
}

// --- terminal lokal (src-tauri/src/local_term.rs) ---

/** Shell yang terpasang. `program` = nama file programnya, sebagai keterangan. */
export interface ShellChoice {
  key: string;
  name: string;
  program: string;
}

/** Mendeteksi ulang shell yang terpasang; yang pertama adalah pilihan utama. */
export function shellList(): Promise<ShellChoice[]> {
  return invoke("shell_list");
}

/** Shell dipilih lewat key dari `shellList`, bukan lewat perintahnya. */
export function localSession(id: number, shell: string): TerminalSession {
  return {
    id,
    kind: "local",
    open: (size, onOutput, onState) =>
      invoke("shell_open", {
        id,
        shell,
        ...size,
        onOutput: new Channel<ArrayBuffer>(onOutput),
        onState: new Channel<TabState>(onState),
      }),
    ...tabCommands(id),
  };
}

// --- snippet (src-tauri/src/snippets.rs) ---

export type SnippetScope =
  | { kind: "all" }
  | { kind: "group"; path: string }
  | { kind: "host"; name: string };

/** `marked` = ditandai user, `pattern` = perintahnya cocok dengan pola berbahaya. */
export type SnippetDanger = { kind: "marked" } | { kind: "pattern"; pattern: string };

export interface SnippetInput {
  id: string;
  title: string;
  /** Baris dipisah `\n`. */
  command: string;
  /** Kirim Enter di akhir, jadi snippet langsung berjalan. */
  enter: boolean;
  /** Id kategori; kosong berarti tanpa kategori. */
  category: string;
  favorite: boolean;
  dangerous: boolean;
  scope: SnippetScope;
  /** Nilai bawaan variabel `${nama}`. */
  variables: Record<string, string>;
}

export interface Snippet extends SnippetInput {
  danger: SnippetDanger | null;
  variableNames: string[];
}

export interface SnippetCategory {
  id: string;
  name: string;
}

export interface SnippetList {
  snippets: Snippet[];
  categories: SnippetCategory[];
}

export interface TabSnippet extends Snippet {
  /** Nilai awal variabel: yang terakhir dipakai di host ini, atau nilai bawaan snippet. */
  values: Record<string, string>;
}

export interface TabSnippets {
  hostName: string;
  snippets: TabSnippet[];
  categories: SnippetCategory[];
}

export type SnippetChange =
  | { kind: "delete"; id: string }
  | { kind: "favorite"; id: string; favorite: boolean }
  | { kind: "move"; id: string; to: number }
  | { kind: "addCategory"; name: string }
  | { kind: "renameCategory"; id: string; name: string }
  | { kind: "moveCategory"; id: string; delta: number }
  | { kind: "deleteCategory"; id: string };

export interface SnippetConfirm {
  danger: SnippetDanger | null;
  /** Baris awal langsung berjalan, karena shell tidak memakai bracketed paste. */
  runsEarly: boolean;
  /** Host sensitif, dan snippet ini langsung berjalan. */
  guarded: boolean;
  /** Perintah dengan variabel yang sudah diisi. */
  command: string;
}

export type SnippetUsed =
  | ({ kind: "confirm" } & SnippetConfirm)
  | { kind: "sent" }
  | { kind: "copied"; text: string };

export interface SnippetImportReport {
  added: number;
  existing: number;
  categoriesAdded: number;
}

export interface SnippetImported {
  list: SnippetList;
  report: SnippetImportReport;
}

export interface SnippetExportOptions {
  ids: string[];
  /** Cakupan host, tanda berbahaya, dan nilai bawaan variabel. */
  extras: boolean;
  allCategories: boolean;
}

export function listSnippets(): Promise<SnippetList> {
  return invoke("snippet_list");
}

export function saveSnippet(snippet: SnippetInput): Promise<SnippetList> {
  return invoke("snippet_save", { snippet });
}

export function changeSnippets(change: SnippetChange): Promise<SnippetList> {
  return invoke("snippet_change", { change });
}

/** Snippet yang berlaku untuk host tab SSH ini. */
export function snippetsForTab(tab: number): Promise<TabSnippets> {
  return invoke("snippet_for_tab", { tab });
}

/** Rust yang membuat dan memeriksa teksnya, lalu mengirimnya langsung ke shell. */
export function sendSnippet(
  tab: number,
  id: string,
  values: Record<string, string>,
  bracketedPaste: boolean,
  confirmed: boolean,
): Promise<SnippetUsed> {
  return invoke("snippet_send", { tab, id, values, bracketedPaste, confirmed });
}

export function copySnippet(
  id: string,
  values: Record<string, string>,
  confirmed: boolean,
): Promise<SnippetUsed> {
  return invoke("snippet_copy", { id, values, confirmed });
}

export function snippetJavaFound(): Promise<boolean> {
  return invoke("snippet_java_found");
}

export function importJavaSnippets(): Promise<SnippetImported> {
  return invoke("snippet_import_java");
}

/** `null` kalau dialog file dibatalkan. */
export function importSnippetFile(): Promise<SnippetImported | null> {
  return invoke("snippet_import_file");
}

export function snippetExportPreview(options: SnippetExportOptions): Promise<string> {
  return invoke("snippet_export_preview", { options });
}

/** Path file yang ditulis, atau `null` kalau dibatalkan. */
export function exportSnippets(options: SnippetExportOptions): Promise<string | null> {
  return invoke("snippet_export", { options });
}
