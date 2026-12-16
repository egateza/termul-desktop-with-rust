import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { FileFieldDialog } from "./FileFieldDialog";
import { LocalPane } from "./LocalPane";
import { inField, isTyping, useTypeAhead } from "./typeAhead";
import { ModeDialog } from "./ModeDialog";
import { startPaneDrag } from "./paneDrag";
import { PathBar } from "./PathBar";
import { onFileDrag } from "./fileDrag";
import { forgetFileIcons, iconExtension, iconKey, useFileIcons } from "./fileIcons";
import {
  baseName,
  childPath,
  copyablePaths,
  COLUMN_WIDTHS,
  FILE_COLUMNS,
  type FileColumn,
  fileColumns,
  fittingColumns,
  formatMode,
  formatSize,
  isNewName,
  nameFilter,
  parentPath,
  printable,
  shortPath,
  type Sort,
  type SortKey,
  sortEntries,
  stemLength,
} from "./files";
import { NO_SELECTION, select } from "./hosts";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import {
  cancelTransfer,
  changeFiles,
  copyFiles,
  type CopyResult,
  deleteFiles,
  downloadFiles,
  type EditRow,
  type FileChange,
  type HostBookmarks,
  listBookmarks,
  listOpenWith,
  loadOpenWithIcon,
  type OpenWithChoice,
  type OpenWithList,
  listFolder,
  type OpenHow,
  openRemoteFile,
  type RemoteEntry,
  type RemoteFolder,
  saveBookmarks,
  type Settings,
  type TransferProgress,
  type UploadSource,
  uploadFiles,
} from "./ipc";
import { Menu, type MenuItem } from "./Menu";

/** Tinggi baris di styles.css. Tetap, supaya folder berisi puluhan ribu file cukup menggambar yang terlihat. */
const ROW = 28;
const EXTRA_ROWS = 10;
/** Sama dengan batas di Rust. */
const WIDTH = { min: 260, max: 1200 };
const SKIPPED_SHOWN = 5;

interface Transfer {
  id: number;
  icon: IconName;
  name: string;
  progress: TransferProgress;
}

type Editing =
  | { kind: "newFolder" }
  | { kind: "rename"; name: string }
  | { kind: "mode"; entries: RemoteEntry[] };

/** Panel file di tab lain yang bisa menerima salinan langsung dari server ini ("Unggah ke"). */
export interface CopyTarget {
  tab: number;
  hostName: string;
  /** Folder yang sedang dibuka di sana. */
  path: string;
}

/** Isi `directory` di tab `tab` berubah karena pekerjaan dari panel lain. `serial` membedakan perubahan yang sama. */
export interface FolderChange {
  tab: number;
  directory: string;
  serial: number;
}

/** Menu "Buka dengan" untuk satu file. */
interface OpenWithMenu {
  entry: RemoteEntry;
  extension: string;
  list: OpenWithList;
  /** URL ikon, sejajar dengan `list.programs`. */
  images: (string | null)[];
  /** Pilihan berikutnya dipakai lagi untuk semua file berekstensi sama. */
  always: boolean;
}

interface Props {
  tab: number;
  hostId: string;
  /** File dari host ini yang sedang diunggah setelah disimpan di editor. */
  uploads: EditRow[];
  /** Pengaturan yang menentukan ikon file. */
  openWith: Settings["openWith"];
  /** Kolom selain nama, dari pengaturan. */
  columns: string[];
  onColumns: (columns: FileColumn[]) => void;
  /** Panel PC di samping panel server (ADR 0014). */
  localPanel: boolean;
  onLocalPanel: (shown: boolean) => void;
  hostName: string;
  /** Host SSH: file bisa diedit sebagai root lewat sudo. Host FTP tidak (ADR 0018). */
  sudo: boolean;
  /** Tujuan "Unggah ke": panel file di tab lain yang tersambung dan sudah membuka folder, urut posisi tab. */
  copyTargets: CopyTarget[];
  /** Folder yang sedang dibuka, atau `null` kalau tidak tersambung. Untuk daftar tujuan "Unggah ke" di panel lain. */
  onFolder: (tab: number, path: string | null) => void;
  /** Perubahan terakhir dari panel lain; folder itu dimuat ulang kalau sedang dibuka. */
  changed: FolderChange | null;
  onChanged: (tab: number, directory: string) => void;
  connected: boolean;
  /** Panel tab lain tetap hidup, supaya foldernya tidak berubah dan unduhannya tetap terlihat. */
  visible: boolean;
  /** Tab SFTP saja: panelnya mengisi seluruh area kerja, tanpa pengatur lebar dan tombol tutup. */
  fill: boolean;
  width: number;
  onWidth: (width: number) => void;
  onClose: () => void;
  onNotify: (text: string, options?: { failed?: boolean; keep?: boolean }) => void;
  /** Jumlah transfer yang masih berjalan, untuk konfirmasi menutup tab atau TermUL. */
  onTransfers: (tab: number, count: number) => void;
}

const clampWidth = (value: number) => Math.round(Math.min(WIDTH.max, Math.max(WIDTH.min, value)));

export function FilePanel(props: Props) {
  const { tab, hostId, uploads, openWith, columns: chosenColumns, onColumns, hostName, sudo, connected, visible } = props;
  const { copyTargets, onFolder, changed, onChanged } = props;
  const { width, onWidth, onClose, onNotify, localPanel, onLocalPanel } = props;
  const localDropId = `local-${tab}`;
  const remoteDropId = `remote-${tab}`;
  /** Folder yang sedang dibuka di panel PC, tujuan unduhan. */
  const [localFolder, setLocalFolder] = useState<string | null>(null);
  const [localReload, setLocalReload] = useState(0);
  const remoteSide = useRef<HTMLDivElement>(null);
  /** Lebar satu panel; dua panel memakai dua kali lipatnya. */
  const panes = localPanel ? 2 : 1;
  const t = useMessages();
  const [folder, setFolder] = useState<RemoteFolder | null>(null);
  const [loading, setLoading] = useState(false);
  const [problem, setProblem] = useState<{ message: string; path: string | null } | null>(null);
  /** Bertambah setiap kali user meminta mengetik path (Ctrl+L). */
  const [editPath, setEditPath] = useState(0);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>({ key: "name", descending: false });
  /** Id-nya nama file. */
  const [selection, setSelection] = useState(NO_SELECTION);
  const [transfers, setTransfers] = useState<Transfer[]>([]);
  const { onTransfers } = props;
  useEffect(() => onTransfers(tab, transfers.length), [tab, transfers.length, onTransfers]);
  const [menu, setMenu] = useState<{
    x: number;
    y: number;
    bookmarks?: HostBookmarks;
    columns?: boolean;
    openWith?: OpenWithMenu;
    copyTo?: boolean;
  } | null>(null);
  const wanted = useMemo(() => fileColumns(chosenColumns), [chosenColumns]);
  const [editing, setEditing] = useState<Editing | null>(null);
  /** File dari aplikasi lain sedang ditarik di atas panel ini. */
  const [dropping, setDropping] = useState(false);
  const [view, setView] = useState({ top: 0, height: 0, width: 0, em: 14 });
  // Sebelum ukurannya diketahui, semua kolom pilihan ditampilkan.
  const columns = view.width > 0 ? fittingColumns(wanted, view.width, view.em) : wanted;
  const grid = ["16px", "minmax(0, 1fr)", ...columns.map((column) => `${COLUMN_WIDTHS[column]}em`)].join(" ");
  /** Lebar selama garisnya ditarik; disimpan setelah dilepas. */
  const [dragged, setDragged] = useState<number | null>(null);
  /** Sama dengan `dragged`, tetapi sudah benar sebelum render berikutnya: gerakan terakhir bisa langsung disusul lepas. */
  const lastWidth = useRef<number | null>(null);
  const drag = (next: number | null) => {
    lastWidth.current = next;
    setDragged(next);
  };
  const panel = useRef<HTMLElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const filterField = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const nextTransfer = useRef(1);
  const shownPath = useRef<string | null>(null);
  /** Folder yang terakhir diminta. Berbeda dengan `shownPath` selama jawabannya belum datang. */
  const wantedPath = useRef<string | null>(null);

  /** `pick` dipilih kalau ada di folder yang sama, misalnya folder yang baru dibuat. */
  const load = useCallback(
    (path: string | null, pick?: string) => {
      wantedPath.current = path;
      // Hanya jawaban untuk permintaan terakhir yang dipakai.
      const current = ++request.current;
      setLoading(true);
      setProblem(null);
      const show = (next: RemoteFolder) => {
        const previous = shownPath.current;
        shownPath.current = next.path;
        wantedPath.current = next.path;
        setFolder(next);
        if (next.path === previous) {
          const names = new Set(next.entries.map(({ name }) => name));
          setSelection((old) =>
            pick !== undefined && names.has(pick)
              ? select(NO_SELECTION, [], pick, "only")
              : { ...old, ids: old.ids.filter((name) => names.has(name)) },
          );
          return;
        }
        setQuery("");
        // Naik satu folder: yang baru ditinggalkan langsung terpilih.
        const wentUp = previous !== null && previous !== "/" && parentPath(previous) === next.path;
        setSelection(wentUp ? select(NO_SELECTION, [], baseName(previous), "only") : NO_SELECTION);
        if (list.current) {
          list.current.scrollTop = 0;
        }
      };
      listFolder(tab, path)
        .then(
          (next) => {
            if (current === request.current) {
              show(next);
            }
          },
          (reason: unknown) => {
            if (current === request.current) {
              setProblem({ message: String(reason), path });
              wantedPath.current = shownPath.current;
            }
          },
        )
        .finally(() => {
          if (current === request.current) {
            setLoading(false);
          }
        });
    },
    [tab],
  );

  // Dimuat saat pertama dibuka dan setiap kali tersambung lagi, bukan setiap kali panelnya ditampilkan.
  const loaded = useRef(false);
  useEffect(() => {
    if (!connected) {
      loaded.current = false;
      request.current++;
      wantedPath.current = null;
      setLoading(false);
      setProblem(null);
      setMenu(null);
      setEditing(null);
    } else if (visible && !loaded.current) {
      loaded.current = true;
      load(shownPath.current);
    }
  }, [connected, visible, load]);

  useEffect(() => {
    const element = list.current;
    if (!element) {
      return;
    }
    const observer = new ResizeObserver(() => {
      const em = Number.parseFloat(getComputedStyle(element).fontSize) || 14;
      setView({ top: element.scrollTop, height: element.clientHeight, width: element.clientWidth, em });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const rows = useMemo(() => {
    const matches = nameFilter(query);
    return sortEntries(
      (folder?.entries ?? []).filter(({ name }) => matches(name)),
      sort,
    );
  }, [folder, query, sort]);
  const order = useMemo(() => rows.map(({ name }) => name), [rows]);
  const fileNames = useMemo(
    () => (folder?.entries ?? []).filter(({ kind, link }) => kind === "file" && !link).map(({ name }) => name),
    [folder],
  );
  const fileIcons = useFileIcons(fileNames, openWith);
  const chosen = useMemo(() => new Set(selection.ids), [selection.ids]);
  // Yang tersembunyi karena disaring tidak ikut diunduh.
  const picked = useMemo(() => rows.filter(({ name }) => chosen.has(name)), [rows, chosen]);
  const dates = useMemo(
    () => new Intl.DateTimeFormat(t.locale, { dateStyle: "medium", timeStyle: "short" }),
    [t],
  );
  const cursor = useMemo(
    () => (selection.cursor === null ? -1 : order.indexOf(selection.cursor)),
    [order, selection.cursor],
  );

  // Baris di luar layar tidak digambar, jadi scrollIntoView tidak bisa dipakai.
  useEffect(() => {
    const element = list.current;
    if (!element || cursor < 0) {
      return;
    }
    if (cursor * ROW < element.scrollTop) {
      element.scrollTop = cursor * ROW;
    } else if ((cursor + 1) * ROW > element.scrollTop + element.clientHeight) {
      element.scrollTop = (cursor + 1) * ROW - element.clientHeight;
    }
  }, [cursor, folder]);

  const usable = connected && folder !== null;
  const goUp = () => {
    if (usable && folder.path !== "/") {
      load(parentPath(folder.path));
    }
  };
  const refresh = () => {
    if (connected) {
      load(shownPath.current);
    }
  };

  /** Setelah isi `directory` berubah. Tidak mengganggu kalau user sudah pindah ke folder lain. */
  const reloadIfShown = (directory: string, pick?: string) => {
    if (wantedPath.current === directory) {
      load(directory, pick);
    }
  };
  const shownFolder = connected ? (folder?.path ?? null) : null;
  useEffect(() => onFolder(tab, shownFolder), [tab, shownFolder, onFolder]);
  useEffect(() => () => onFolder(tab, null), [tab, onFolder]);
  // Selalu versi terbaru, supaya perubahan yang sama tidak dimuat ulang dua kali.
  const reloadLatest = useRef(reloadIfShown);
  useEffect(() => {
    reloadLatest.current = reloadIfShown;
  });
  useEffect(() => {
    if (changed?.tab === tab) {
      reloadLatest.current(changed.directory);
    }
  }, [changed, tab]);

  /** Pekerjaan yang lama, tampil di daftar bawah sejak progres pertamanya. */
  const track = <T,>(
    icon: IconName,
    name: string,
    start: (id: number, onProgress: (progress: TransferProgress) => void) => Promise<T>,
  ): Promise<T> => {
    const id = nextTransfer.current++;
    const onProgress = (progress: TransferProgress) => {
      const next = { id, icon, name, progress };
      setTransfers((existing) =>
        existing.some((transfer) => transfer.id === id)
          ? existing.map((transfer) => (transfer.id === id ? next : transfer))
          : [...existing, next],
      );
    };
    return start(id, onProgress).finally(() =>
      setTransfers((existing) => existing.filter((transfer) => transfer.id !== id)),
    );
  };
  const nameOf = (entries: RemoteEntry[]) =>
    entries.length === 1 && entries[0] ? printable(entries[0].name) : t.files.items(entries.length);
  const pathsOf = (directory: string, entries: RemoteEntry[]) =>
    entries.map((entry) => childPath(directory, entry.name));
  const notifyCopied = (
    result: CopyResult,
    done: (files: number, size: string, folder: string) => string,
    skipped: (count: number, names: string[]) => string,
  ) => {
    const text = done(result.files, formatSize(result.bytes, t.locale), printable(result.folder));
    if (result.skippedCount === 0) {
      onNotify(text);
    } else {
      const shown = result.skipped.slice(0, SKIPPED_SHOWN).map(printable);
      onNotify(`${text}. ${skipped(result.skippedCount, shown)}`, { keep: true });
    }
  };

  const download = (entries: RemoteEntry[]) => {
    if (!usable || entries.length === 0) {
      return;
    }
    const name = nameOf(entries);
    const paths = pathsOf(folder.path, entries);
    // Dengan panel PC, langsung ke folder yang sedang dibuka di sana.
    const target = localPanel ? (localFolder ?? undefined) : undefined;
    track("download", name, (id, onProgress) => downloadFiles(tab, id, paths, onProgress, target))
      .then(
        (result) => result && notifyCopied(result, t.files.done, t.files.skipped),
        (reason: unknown) => onNotify(t.files.failed(name, printable(String(reason))), { failed: true }),
      )
      .finally(() => {
        if (target) {
          setLocalReload((count) => count + 1);
        }
      });
  };

  const upload = (source: UploadSource) => {
    if (!usable) {
      return;
    }
    const directory = folder.path;
    const name = t.files.uploadTo(printable(directory));
    track("upload", name, (id, onProgress) => uploadFiles(tab, id, directory, source, onProgress))
      .then(
        (result) => result && notifyCopied(result, t.files.uploaded, t.files.uploadSkipped),
        (reason: unknown) => onNotify(t.files.uploadFailed(printable(String(reason))), { failed: true }),
      )
      // Juga setelah gagal atau dibatalkan: sebagian isi folder bisa sudah terkirim.
      .finally(() => reloadIfShown(directory));
  };
  // Selalu versi terbaru, supaya pendengar drop tidak dipasang ulang di setiap render.
  const uploadLatest = useRef(upload);
  useEffect(() => {
    uploadLatest.current = upload;
  });
  useEffect(() => {
    if (!visible || !usable) {
      return;
    }
    const stop = onFileDrag((drag) => {
      if (drag.kind === "left") {
        setDropping(false);
        return;
      }
      const scale = window.devicePixelRatio;
      // Dialog yang terbuka di atas panel ikut menghalangi.
      const under = document.elementFromPoint(drag.x / scale, drag.y / scale);
      // Hanya panel server: panel PC bukan tempat untuk mengunggah.
      const inside = remoteSide.current?.contains(under) === true && !under?.closest("dialog");
      setDropping(inside && drag.kind === "over");
      if (inside && drag.kind === "dropped") {
        uploadLatest.current({ kind: "dropped", token: drag.token });
      }
    });
    return () => {
      stop();
      setDropping(false);
    };
  }, [visible, usable]);

  /** Salin antar-server, langsung dari server ini ke folder yang sedang dibuka di panel `target`. */
  const copyTo = (target: CopyTarget, entries: RemoteEntry[]) => {
    if (!usable || entries.length === 0) {
      return;
    }
    const paths = pathsOf(folder.path, entries);
    const host = printable(target.hostName);
    track("upload", t.files.copyName(nameOf(entries), host), (id, onProgress) =>
      copyFiles(tab, id, paths, target.tab, target.path, onProgress),
    )
      .then(
        (result) =>
          result &&
          notifyCopied(result, (files, size, folder) => t.files.copiedTo(files, size, host, folder), t.files.uploadSkipped),
        (reason: unknown) => onNotify(t.files.copyFailed(printable(String(reason))), { failed: true }),
      )
      // Juga setelah gagal atau dibatalkan: sebagian isinya bisa sudah terkirim.
      .finally(() => onChanged(target.tab, target.path));
  };
  const copyToGroups = (entries: RemoteEntry[]): MenuItem[][] => [
    copyTargets.map((target) => ({
      icon: "sftp",
      label: t.files.copyTarget(printable(target.hostName), shortPath(printable(target.path))),
      run: () => copyTo(target, entries),
    })),
    [],
  ];

  const remove = (entries: RemoteEntry[]) => {
    if (!usable || entries.length === 0) {
      return;
    }
    const directory = folder.path;
    const paths = pathsOf(directory, entries);
    const name = t.files.deleteName(nameOf(entries));
    track("delete", name, (id, onProgress) => deleteFiles(tab, id, paths, onProgress))
      .then(
        (count) => count !== null && onNotify(t.files.deleted(count)),
        (reason: unknown) => onNotify(t.files.deleteFailed(printable(String(reason))), { failed: true }),
      )
      .finally(() => reloadIfShown(directory));
  };

  const copyPaths = (paths: string[]) => {
    const text = copyablePaths(paths);
    if (text === null) {
      onNotify(t.files.notCopied, { failed: true });
      return;
    }
    navigator.clipboard.writeText(text).then(
      () => onNotify(t.files.copied),
      (reason: unknown) => onNotify(String(reason), { failed: true }),
    );
  };

  const change = (next: FileChange, directory: string, pick?: string) =>
    changeFiles(tab, next).finally(() => reloadIfShown(directory, pick));

  const openFile = (entry: RemoteEntry, how: OpenHow, choice?: { with: OpenWithChoice; always: boolean }) => {
    if (!usable) {
      return;
    }
    const name = printable(entry.name);
    const path = childPath(folder.path, entry.name);
    track(how === "view" ? "show" : how === "root" ? "lock" : "edit", t.files.opening(name), (id, onProgress) =>
      openRemoteFile(tab, id, path, how, onProgress, choice),
    )
      .then(
        (opened) => opened === "readOnly" && onNotify(t.files.readOnly(name), { keep: true }),
        (reason: unknown) => onNotify(t.files.openFailed(name, printable(String(reason))), { failed: true }),
      )
      .finally(() => {
        if (choice?.always) {
          forgetFileIcons();
        }
      });
  };

  /** Daftar program untuk "Buka dengan", beserta ikonnya, lalu menunya. */
  const showOpenWith = (entry: RemoteEntry, at: { x: number; y: number }) => {
    const extension = iconExtension(entry.name);
    if (extension === null) {
      onNotify(t.files.openWithNoExtension, { failed: true });
      return;
    }
    listOpenWith(extension)
      .then(async (list) => {
        const ids = [...list.programs.map(({ id }) => id), ...list.editors.map((name) => `editor:${name}`)];
        const images = await Promise.all(
          ids.map((id) =>
            loadOpenWithIcon(extension, id).then(
              (bytes) => (bytes.byteLength > 0 ? URL.createObjectURL(new Blob([bytes], { type: "image/png" })) : null),
              () => null,
            ),
          ),
        );
        setMenu({ ...at, openWith: { entry, extension, list, images, always: false } });
      })
      .catch((reason: unknown) => onNotify(String(reason), { failed: true }));
  };
  const openWithGroups = ({ entry, extension, list, images, always }: OpenWithMenu): MenuItem[][] => [
    list.editors.map((name, index) => ({
      icon: "edit",
      image: images[list.programs.length + index] ?? undefined,
      label: printable(name),
      keys: `editor:${name}` === list.chosen ? t.files.openWithChosen : undefined,
      run: () => openFile(entry, "edit", { with: { kind: "editor", name }, always }),
    })),
    list.programs.map(({ id, label }, index) => ({
      icon: "file",
      image: images[index] ?? undefined,
      label: printable(label),
      keys: id === list.chosen ? t.files.openWithChosen : undefined,
      run: () => openFile(entry, "edit", { with: { kind: "program", id }, always }),
    })),
    [
      {
        icon: "open-external",
        label: t.files.openWithOther,
        run: () => openFile(entry, "edit", { with: { kind: "other" }, always }),
      },
    ],
    [
      {
        icon: "check",
        label: t.files.openWithAlways(extension),
        checked: always,
        run: () =>
          setMenu((old) => (old?.openWith ? { ...old, openWith: { ...old.openWith, always: !always } } : old)),
      },
    ],
  ];

  const open = (entry: RemoteEntry) => {
    if (usable && entry.kind === "directory") {
      load(childPath(folder.path, entry.name));
    } else if (entry.kind === "file") {
      openFile(entry, "auto");
    } else {
      download([entry]);
    }
  };

  const showBookmarks = (at: { x: number; y: number }) => {
    listBookmarks(hostId).then(
      (bookmarks) => setMenu({ ...at, bookmarks }),
      (reason: unknown) => onNotify(String(reason), { failed: true }),
    );
  };
  /** `shared` = daftar untuk semua host. `add` = tambah atau hapus folder ini. */
  const changeBookmark = (lists: HostBookmarks, shared: boolean, path: string, add: boolean) => {
    const current = shared ? lists.shared : lists.host;
    const next = add ? [...current, path] : current.filter((saved) => saved !== path);
    saveBookmarks(hostId, shared, next).then(
      () => add && onNotify(t.files.bookmarkAdded(printable(path))),
      (reason: unknown) => onNotify(String(reason), { failed: true }),
    );
  };
  const bookmarkGroups = (path: string, lists: HostBookmarks): MenuItem[][] => {
    const go = (saved: string): MenuItem => ({ icon: "folder", label: printable(saved), run: () => load(saved) });
    const saved = lists.host.includes(path) || lists.shared.includes(path);
    const changes: MenuItem[] = [];
    if (!lists.host.includes(path)) {
      const run = () => changeBookmark(lists, false, path, true);
      changes.push({ icon: "tag", label: t.files.bookmarkAdd, keys: "Ctrl+D", run });
    }
    if (!lists.shared.includes(path)) {
      const run = () => changeBookmark(lists, true, path, true);
      changes.push({ icon: "tag", label: t.files.bookmarkAddShared, run });
    }
    if (saved) {
      changes.push({
        icon: "delete",
        label: t.files.bookmarkRemove,
        run: () => {
          if (lists.host.includes(path)) {
            changeBookmark(lists, false, path, false);
          }
          if (lists.shared.includes(path)) {
            changeBookmark(lists, true, path, false);
          }
        },
      });
    }
    return [lists.host.map(go), lists.shared.map(go), changes];
  };
  const addBookmark = () => {
    if (!usable) {
      return;
    }
    const path = folder.path;
    listBookmarks(hostId).then(
      (lists) => {
        if (lists.host.includes(path)) {
          onNotify(t.files.bookmarkAdded(printable(path)));
        } else {
          changeBookmark(lists, false, path, true);
        }
      },
      (reason: unknown) => onNotify(String(reason), { failed: true }),
    );
  };

  const renamePicked = () => {
    const [entry, ...others] = picked;
    if (usable && entry && others.length === 0) {
      setEditing({ kind: "rename", name: entry.name });
    }
  };

  const menuGroups = (path: string): MenuItem[][] => {
    const [first, ...others] = picked;
    const single = others.length === 0 ? first : undefined;
    const forPicked: MenuItem[] = [];
    const changes: MenuItem[] = [];
    if (single?.kind === "directory") {
      forPicked.push({ icon: "folder-open", label: t.files.open, keys: "Enter", run: () => open(single) });
    }
    if (single?.kind === "file") {
      forPicked.push(
        { icon: "file", label: t.files.open, keys: "Enter", run: () => open(single) },
        { icon: "edit", label: t.files.edit, run: () => openFile(single, "edit") },
        { icon: "show", label: t.files.view, run: () => openFile(single, "view") },
      );
      if (sudo) {
        forPicked.push({ icon: "lock", label: t.files.editAsRoot, run: () => openFile(single, "root") });
      }
      forPicked.push({ icon: "open-external", label: t.files.openWith, run: () => showOpenWith(single, lastMenu) });
    }
    if (first) {
      forPicked.push(
        { icon: "download", label: t.files.download, run: () => download(picked) },
        { icon: "upload", label: t.files.uploadToServer, run: () => setMenu({ ...lastMenu, copyTo: true }) },
        { icon: "copy", label: t.files.copyPath, run: () => copyPaths(pathsOf(path, picked)) },
      );
    }
    if (single) {
      changes.push({ icon: "file-text", label: t.files.rename, keys: "F2", run: renamePicked });
    }
    if (first) {
      changes.push(
        {
          icon: "permissions",
          label: t.files.changeMode,
          run: () => setEditing({ kind: "mode", entries: picked }),
        },
        { icon: "delete", label: t.common.delete, keys: "Del", danger: true, run: () => remove(picked) },
      );
    }
    return [
      forPicked,
      changes,
      [
        { icon: "upload", label: t.files.uploadFiles, run: () => upload({ kind: "files" }) },
        { icon: "upload", label: t.files.uploadFolder, run: () => upload({ kind: "folder" }) },
        {
          icon: "folder-add",
          label: t.files.newFolder,
          keys: "F7",
          run: () => setEditing({ kind: "newFolder" }),
        },
      ],
      [
        { icon: "copy", label: t.files.copyFolderPath, run: () => copyPaths([path]) },
        { icon: "refresh", label: t.files.reload, keys: "F5", run: refresh },
        { icon: "display-settings", label: t.files.chooseColumns, run: () => setMenu({ ...lastMenu, columns: true }) },
      ],
    ];
  };
  const lastMenu = menu ?? { x: 0, y: 0 };
  const columnGroups = (): MenuItem[][] => [
    FILE_COLUMNS.map((column) => ({
      icon: "check",
      label: t.files.columns[column],
      checked: wanted.includes(column),
      run: () => {
        const shown = wanted.includes(column);
        onColumns(shown ? wanted.filter((other) => other !== column) : fileColumns([...wanted, column]));
      },
    })),
  ];
  const onContextMenu = (event: MouseEvent) => {
    event.preventDefault();
    if (!usable) {
      return;
    }
    if (event.button !== 2) {
      // Dari keyboard: di bawah baris yang sedang dipilih, kalau terlihat.
      const row = list.current?.querySelector("[data-cursor]")?.getBoundingClientRect();
      const area = list.current?.getBoundingClientRect();
      setMenu({ x: (row ?? area)?.left ?? 0, y: row?.bottom ?? area?.top ?? 0 });
      return;
    }
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-index]") : null;
    const name = row ? order[Number(row.dataset.index)] : undefined;
    if (name === undefined) {
      setSelection(NO_SELECTION);
    } else if (!chosen.has(name)) {
      setSelection(select(selection, order, name, "only"));
    }
    setMenu({ x: event.clientX, y: event.clientY });
  };

  const editDialog = (path: string, what: Editing) => {
    const onDone = () => setEditing(null);
    if (what.kind === "newFolder") {
      return (
        <FileFieldDialog
          title={t.files.newFolderTitle}
          label={t.files.newFolderLabel(printable(path))}
          accept={t.files.create}
          valid={isNewName}
          onSubmit={(name) => change({ kind: "makeDirectory", directory: path, name }, path, name)}
          onClose={onDone}
        />
      );
    }
    if (what.kind === "rename") {
      const old = what.name;
      return (
        <FileFieldDialog
          title={t.files.renameTitle}
          label={t.files.renameLabel(printable(old))}
          accept={t.common.save}
          initial={old}
          selected={stemLength(old)}
          valid={(name) => isNewName(name) && name !== old}
          onSubmit={(name) => change({ kind: "rename", path: childPath(path, old), name }, path, name)}
          onClose={onDone}
        />
      );
    }
    const { entries } = what;
    return (
      <ModeDialog
        name={nameOf(entries)}
        entries={entries}
        onSubmit={async (changes) => {
          for (const { entries: changed, mode } of changes) {
            await change({ kind: "setMode", paths: pathsOf(path, changed), mode }, path);
          }
        }}
        onClose={onDone}
      />
    );
  };

  const moveTo = (index: number, extend: boolean) => {
    const name = order[Math.min(Math.max(index, 0), order.length - 1)];
    if (name !== undefined) {
      setSelection(select(selection, order, name, extend ? "range" : "only"));
    }
  };
  const onListKey = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.altKey || event.metaKey) {
      if (event.ctrlKey && !event.altKey && !event.shiftKey && event.code === "KeyA") {
        event.preventDefault();
        setSelection({ ...selection, ids: order });
      }
      return;
    }
    const page = Math.max(1, Math.floor(view.height / ROW) - 1);
    const targets: Record<string, number> = {
      ArrowDown: cursor + 1,
      ArrowUp: cursor - 1,
      PageDown: cursor + page,
      PageUp: cursor - page,
      Home: 0,
      End: order.length - 1,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      event.preventDefault();
      moveTo(target, event.shiftKey);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const entry = rows[cursor];
      if (picked.length > 1) {
        download(picked);
      } else if (entry) {
        open(entry);
      }
    } else if (event.key === "Backspace") {
      event.preventDefault();
      goUp();
    } else if (event.key === "Delete") {
      remove(picked);
    } else if (event.key === "F2") {
      renamePicked();
    } else if (event.key === "Escape") {
      setQuery("");
    }
  };
  // Mengetik di mana pun di panel, selain kotak isian, melompat ke nama yang cocok.
  const typeAhead = useTypeAhead(order, (index) => moveTo(index, false));
  const onPanelKey = (event: KeyboardEvent) => {
    if (isTyping(event) && !inField(event) && usable && typeAhead.type(event.key, event.timeStamp)) {
      event.preventDefault();
      list.current?.focus();
    } else if (event.key === "F5") {
      event.preventDefault();
      refresh();
    } else if (event.key === "F7") {
      event.preventDefault();
      if (usable) {
        setEditing({ kind: "newFolder" });
      }
    } else if (event.ctrlKey && !event.shiftKey && !event.altKey && event.code === "KeyF") {
      event.preventDefault();
      filterField.current?.select();
    } else if (event.ctrlKey && !event.shiftKey && !event.altKey && event.code === "KeyD") {
      event.preventDefault();
      addBookmark();
    } else if (event.ctrlKey && !event.shiftKey && !event.altKey && event.code === "KeyL") {
      event.preventDefault();
      setEditPath((count) => count + 1);
    }
  };
  const onRowClick = (event: MouseEvent, name: string) => {
    const mode = event.shiftKey ? "range" : event.ctrlKey ? "toggle" : "only";
    setSelection(select(selection, order, name, mode));
  };

  const firstRow = Math.max(0, Math.floor(view.top / ROW) - EXTRA_ROWS);
  const lastRow = Math.ceil((view.top + view.height) / ROW) + EXTRA_ROWS;
  const rowId = (index: number) => `file-${tab}-${index}`;
  let notice: string | null = null;
  if (!connected) {
    notice = t.files.offline;
  } else if (folder && rows.length === 0) {
    notice = folder.entries.length === 0 ? t.files.empty : t.files.noMatch;
  }

  return (
    <aside
      ref={panel}
      className="file-panel"
      data-dropping={dropping || undefined}
      hidden={!visible}
      data-fill={props.fill || undefined}
      style={props.fill ? undefined : { width: (dragged ?? width) * panes }}
      data-panes={panes}
      aria-label={t.files.title(hostName)}
      onKeyDown={onPanelKey}
    >
      {!props.fill && (
        <div
          className="file-resize"
          role="separator"
          aria-orientation="vertical"
          aria-label={t.files.resize}
          aria-valuemin={WIDTH.min}
          aria-valuemax={WIDTH.max}
          aria-valuenow={dragged ?? width}
          tabIndex={0}
          onPointerDown={(event) => {
            event.currentTarget.setPointerCapture(event.pointerId);
            // Yang tampil bisa lebih sempit dari yang tersimpan, kalau window-nya kecil.
            drag(clampWidth((event.currentTarget.parentElement?.offsetWidth ?? width * panes) / panes));
          }}
          onPointerMove={(event) => {
            const right = event.currentTarget.parentElement?.getBoundingClientRect().right;
            if (lastWidth.current !== null && right !== undefined) {
              drag(clampWidth((right - event.clientX) / panes));
            }
          }}
          onLostPointerCapture={() => {
            if (lastWidth.current !== null) {
              onWidth(lastWidth.current);
              drag(null);
            }
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
              event.preventDefault();
              onWidth(clampWidth(width + (event.key === "ArrowLeft" ? 20 : -20)));
            }
          }}
        />
      )}
      {localPanel && (
        <LocalPane
          dropId={localDropId}
          remoteDropId={remoteDropId}
          openWith={openWith}
          reload={localReload}
          onFolder={setLocalFolder}
          onUpload={(paths) => upload({ kind: "local", paths })}
          onNotify={onNotify}
        />
      )}
      <div ref={remoteSide} className="file-side remote-side" data-pane-drop={remoteDropId}>
      <div className="file-tools">
        <button
          type="button"
          className="plain"
          aria-label={t.files.up}
          data-tip={t.files.up}
          disabled={!usable || folder.path === "/"}
          onClick={goUp}
        >
          <Icon name="folder-up" />
        </button>
        <button
          type="button"
          className="plain"
          aria-label={t.files.home}
          data-tip={t.files.home}
          disabled={!connected}
          onClick={() => load("~")}
        >
          <Icon name="home" />
        </button>
        <PathBar
          path={folder?.path ?? null}
          disabled={!connected}
          editRequest={editPath}
          onOpen={(path) => {
            if (connected) {
              load(path);
            }
          }}
          onDone={() => list.current?.focus()}
        />
        <button
          type="button"
          className="plain"
          aria-label={t.files.bookmarks}
          aria-haspopup="menu"
          data-tip={t.files.bookmarksTip}
          disabled={!usable}
          onClick={({ currentTarget }) => {
            const box = currentTarget.getBoundingClientRect();
            showBookmarks({ x: box.left, y: box.bottom + 2 });
          }}
        >
          <Icon name="tag" />
        </button>
        <button
          type="button"
          className="plain"
          aria-label={t.files.refresh}
          data-tip={t.files.refresh}
          disabled={!connected}
          onClick={refresh}
        >
          <Icon name="refresh" />
        </button>
        <button
          type="button"
          className="plain"
          aria-label={t.local.toggle}
          aria-pressed={localPanel}
          data-tip={t.local.toggleTip}
          onClick={() => onLocalPanel(!localPanel)}
        >
          <Icon name="split-right" />
        </button>
        {!props.fill && (
          <button type="button" className="plain" aria-label={t.files.close} data-tip={t.files.close} onClick={onClose}>
            <Icon name="close" />
          </button>
        )}
      </div>
      <div className="file-tools file-actions">
        <input
          ref={filterField}
          className="field"
          type="search"
          aria-label={t.files.filter}
          placeholder={t.files.filter}
          data-tip={t.files.filterTip}
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" || event.key === "ArrowDown") {
              event.preventDefault();
              list.current?.focus();
              moveTo(Math.max(cursor, 0), false);
            } else if (event.key === "Escape" && !query) {
              list.current?.focus();
            }
          }}
        />
        <button
          type="button"
          className="button"
          aria-label={t.files.upload}
          data-tip={t.files.uploadTip}
          disabled={!usable}
          onClick={() => upload({ kind: "files" })}
        >
          <Icon name="upload" />
          <span>{t.files.upload}</span>
        </button>
        <button
          type="button"
          className="button"
          aria-label={t.files.download}
          data-tip={localPanel ? t.local.downloadTip : t.files.downloadTip}
          disabled={!usable || picked.length === 0}
          onClick={() => download(picked)}
        >
          <Icon name="download" />
          <span>{t.files.download}</span>
        </button>
        <button
          type="button"
          className="plain"
          aria-label={t.files.actions}
          aria-haspopup="menu"
          data-tip={t.files.actions}
          disabled={!usable}
          onClick={({ currentTarget }) => {
            const box = currentTarget.getBoundingClientRect();
            setMenu({ x: box.left, y: box.bottom + 2 });
          }}
        >
          <Icon name="more" />
        </button>
      </div>
      {problem && (
        <p className="file-message" role="alert">
          {printable(problem.message)}
          <button type="button" className="button" onClick={() => load(problem.path)}>
            {t.files.retry}
          </button>
        </p>
      )}
      {folder?.truncated && <p className="file-message">{t.files.truncated(folder.entries.length)}</p>}
      <div className="file-table" style={{ "--file-grid": grid } as CSSProperties}>
        {typeAhead.text && (
          <span className="type-ahead" aria-live="polite">
            {typeAhead.text}
          </span>
        )}
        <div
          className="file-row file-head"
          onContextMenu={(event) => {
            event.preventDefault();
            if (usable) {
              setMenu({ x: event.clientX, y: event.clientY, columns: true });
            }
          }}
        >
          {(["name", ...columns] as SortKey[]).map((key) => (
            <button
              key={key}
              type="button"
              className={`file-${key}`}
              aria-pressed={sort.key === key}
              onClick={() => setSort({ key, descending: sort.key === key && !sort.descending })}
            >
              {t.files.columns[key]}
              {sort.key === key && (
                <Icon name="chevron-down" size={12} className={sort.descending ? undefined : "flip"} />
              )}
            </button>
          ))}
        </div>
        <div
          ref={list}
          className="file-list"
          role="listbox"
          aria-multiselectable="true"
          aria-label={t.files.list}
          aria-busy={loading}
          aria-activedescendant={cursor >= firstRow && cursor < lastRow ? rowId(cursor) : undefined}
          tabIndex={0}
          onKeyDown={onListKey}
          onContextMenu={onContextMenu}
          onScroll={({ currentTarget }) =>
            setView((old) => ({ ...old, top: currentTarget.scrollTop, height: currentTarget.clientHeight }))
          }
        >
          {notice && <p className="muted">{notice}</p>}
          <div className="file-rows" style={{ height: rows.length * ROW }}>
            {rows.slice(firstRow, lastRow).map((entry, offset) => {
              const index = firstRow + offset;
              const name = printable(entry.name);
              const mode = entry.mode === null ? "" : formatMode(entry.mode);
              const owner = [entry.owner, entry.group].filter(Boolean).map(printable).join(":");
              const details = [name, `${mode} ${owner}`.trim(), entry.link && t.files.link];
              const extension = entry.kind === "file" && !entry.link ? iconExtension(entry.name) : null;
              const image = extension === null ? undefined : fileIcons.get(iconKey(openWith, extension));
              return (
                <div
                  key={index}
                  id={rowId(index)}
                  className="file-row"
                  role="option"
                  aria-selected={chosen.has(entry.name)}
                  aria-posinset={index + 1}
                  aria-setsize={rows.length}
                  data-index={index}
                  data-cursor={index === cursor || undefined}
                  data-tip={details.filter(Boolean).join("\n")}
                  style={{ top: index * ROW }}
                  onClick={(event) => onRowClick(event, entry.name)}
                  onDoubleClick={() => open(entry)}
                  onPointerDown={(event) => {
                    if (!localPanel) {
                      return;
                    }
                    const dragged = chosen.has(entry.name) ? picked : [entry];
                    const label = dragged.length === 1 ? printable(entry.name) : t.files.items(dragged.length);
                    startPaneDrag(event, remoteDropId, label, (target) => {
                      if (target === localDropId) {
                        download(dragged);
                      }
                    });
                  }}
                >
                  {image ? (
                    <img className="icon file-icon" src={image} alt="" width={16} height={16} draggable={false} />
                  ) : (
                    <Icon name={entry.kind === "directory" ? "folder" : entry.link ? "symlink" : "file"} />
                  )}
                  <span>{name}</span>
                  {columns.map((column) => (
                    <span key={column} className={`file-${column}`}>
                      {column === "size"
                        ? entry.kind === "file" && formatSize(entry.size, t.locale)
                        : column === "modified"
                          ? entry.modified !== null && dates.format(entry.modified * 1000)
                          : column === "mode"
                            ? mode
                            : printable(entry[column])}
                    </span>
                  ))}
                </div>
              );
            })}
          </div>
        </div>
      </div>
      {(transfers.length > 0 || uploads.length > 0) && (
        <ul className="transfers" aria-label={t.files.transfers}>
          {transfers.map(({ id, icon, name, progress }) => (
            <TransferRow
              key={`transfer-${id}`}
              icon={icon}
              name={name}
              state={
                progress.kind === "copying"
                  ? t.files.copying(formatSize(progress.done, t.locale), formatSize(progress.total, t.locale))
                  : progress.kind === "deleting"
                    ? t.files.deleting(progress.done)
                    : t.files[progress.kind]
              }
              done={progress.kind === "copying" ? progress.done : 0}
              total={progress.kind === "copying" ? progress.total : 1}
              onCancel={() => {
                cancelTransfer(tab, id).catch((reason: unknown) => onNotify(String(reason), { failed: true }));
              }}
            />
          ))}
          {/* Upload setelah simpan di editor berjalan sendiri di Rust, jadi tidak bisa dibatalkan dari sini. */}
          {/* Lewat sudo, isinya dikirim dulu ke file sementara, lalu dipasang script sudo. */}
          {uploads.map(({ id, path, sent, root }) => (
            <TransferRow
              key={`upload-${id}`}
              icon="upload"
              name={t.files.saving(printable(baseName(path)))}
              state={
                sent && !(root && sent.done >= sent.total)
                  ? t.files.copying(formatSize(sent.done, t.locale), formatSize(sent.total, t.locale))
                  : t.files.installing
              }
              done={sent?.done ?? 0}
              total={sent?.total ?? 1}
            />
          ))}
        </ul>
      )}
      <div className="file-status muted">
        <span>{folder && t.files.count(rows.length, folder.entries.length)}</span>
        <span role="status">{loading ? t.files.loading : picked.length > 0 && t.files.selected(picked.length)}</span>
      </div>
      {menu && usable && (
        <Menu
          label={
            menu.columns
              ? t.files.chooseColumns
              : menu.bookmarks
                ? t.files.bookmarks
                : menu.openWith
                  ? t.files.openWith
                  : t.files.actions
          }
          groups={
            menu.columns
              ? columnGroups()
              : menu.bookmarks
                ? bookmarkGroups(folder.path, menu.bookmarks)
                : menu.openWith
                  ? openWithGroups(menu.openWith)
                  : menu.copyTo
                    ? copyToGroups(picked)
                    : menuGroups(folder.path)
          }
          titles={
            menu.bookmarks
              ? [t.files.bookmarksHost, t.files.bookmarksShared]
              : menu.openWith
                ? [t.files.openWithEditors, menu.openWith.list.textEditors ? t.files.openWithTextEditors : undefined]
                : undefined
          }
          empty={menu.bookmarks ? t.files.bookmarkEmpty : menu.copyTo ? t.files.uploadToNone : undefined}
          note={menu.columns && columns.length < wanted.length ? t.files.columnsHidden : undefined}
          at={menu}
          onClose={() => {
            setMenu(null);
            list.current?.focus();
          }}
        />
      )}
      {editing && usable && editDialog(folder.path, editing)}
      </div>
    </aside>
  );
}

/** Satu baris di daftar pekerjaan file. Tanpa `onCancel`, tidak ada tombol batal. */
function TransferRow(props: {
  icon: IconName;
  name: string;
  state: string;
  done: number;
  total: number;
  onCancel?: () => void;
}) {
  const t = useMessages();
  const { icon, name, state, done, total, onCancel } = props;
  return (
    <li>
      <Icon name={icon} size={14} />
      <span className="transfer-name">{name}</span>
      <span className="muted">{state}</span>
      {onCancel && (
        <button
          type="button"
          className="plain"
          aria-label={t.files.cancel(name)}
          data-tip={t.files.cancel(name)}
          onClick={onCancel}
        >
          <Icon name="close" size={14} />
        </button>
      )}
      {/* Selalu dengan nilai: tanpa nilai, browser menjalankan animasi terus-menerus. */}
      <progress aria-label={name} max={Math.max(total, done, 1)} value={done} />
    </li>
  );
}
