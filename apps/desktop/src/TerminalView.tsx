import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebglAddon } from "@xterm/addon-webgl";
import { type ITheme, Terminal } from "@xterm/xterm";
import { useEffect, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { SessionNotice, Settings, TabState, TerminalSession } from "./ipc";
import { PasteDialog } from "./PasteDialog";
import { runsImmediately } from "./paste";
import { SearchBar } from "./SearchBar";
import { actionFor, type Action, comboOf } from "./shortcuts";
import { terminalFontFamily } from "./theme";

/** Konfirmasi digabung supaya tidak ada satu IPC per potongan. Harus jauh di bawah MAX_IN_FLIGHT di Rust. */
const ACK_EVERY = 128 * 1024;


interface Props {
  /** Harus nilai yang sama selama tab hidup: nilai baru berarti terminal baru. */
  session: TerminalSession;
  active: boolean;
  theme: ITheme | undefined;
  settings: Settings;
  /** Shortcut yang berlaku; boleh berubah selama tab hidup. */
  shortcuts: Readonly<Record<Action, string>>;
  hostName: string;
  /** Host sensitif: berbingkai merah, dan paste yang bisa langsung berjalan dikonfirmasi dulu. */
  guarded: boolean;
  onError: (reason: unknown) => void;
  /** `null` = mulai menyambung lagi. */
  onEnded: (session: TerminalSession, notice: SessionNotice | null) => void;
  onConnected: (session: TerminalSession, connected: boolean) => void;
}

export function TerminalView(props: Props) {
  const { session, active, theme, settings, hostName, guarded, onError, onEnded, onConnected } = props;
  const t = useMessages();
  const host = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal>(null);
  const fitter = useRef<FitAddon>(null);
  const search = useRef<SearchAddon>(null);
  const reconnect = useRef<() => void>(null);
  const guardedNow = useRef(guarded);
  // Dibaca handler tombol xterm.js, yang dipasang sekali per sesi.
  const shortcuts = useRef(props.shortcuts);
  shortcuts.current = props.shortcuts;
  const [searching, setSearching] = useState(false);
  const [pending, setPending] = useState<string | null>(null);
  const [state, setState] = useState<TabState["kind"] | "connecting">("connecting");

  // Dibaca saat menempel: host bisa diubah menjadi sensitif selagi tab terbuka.
  useEffect(() => {
    guardedNow.current = guarded;
  }, [guarded]);

  useEffect(() => {
    const element = host.current;
    if (!element) {
      return;
    }
    const term = new Terminal({
      allowTransparency: true,
      // Bawaannya membuka link OSC 8 dari server. Link belum didukung, jadi tidak melakukan apa pun.
      linkHandler: { activate: () => undefined },
    });
    const fit = new FitAddon();
    const finder = new SearchAddon();
    term.loadAddon(fit);
    term.loadAddon(finder);
    term.open(element);
    terminal.current = term;
    fitter.current = fit;
    search.current = finder;

    // Tahap capture: sebelum xterm.js mengirimnya ke server.
    const onPaste = (event: ClipboardEvent) => {
      const text = event.clipboardData?.getData("text/plain") ?? "";
      if (guardedNow.current && runsImmediately(text)) {
        event.preventDefault();
        event.stopPropagation();
        setPending(text);
      }
    };
    element.addEventListener("paste", onPaste, { capture: true });

    const observer = new ResizeObserver(() => {
      // Tab tersembunyi berukuran 0; ukuran lamanya dipertahankan.
      if (element.clientWidth > 0 && element.clientHeight > 0) {
        fit.fit();
      }
    });
    observer.observe(element);

    // Server harus tahu ukuran sebenarnya sejak awal.
    fit.fit();

    let ended = false;
    let disposed = false;
    const input = term.onData((data) => {
      if (!ended) {
        session.input(data).catch(onError);
      } else if (data === "\r") {
        connect();
      }
    });
    // `false` = xterm.js tidak meneruskan tombol ini ke server.
    term.attachCustomKeyEventHandler((event) => {
      const combo = comboOf(event);
      // Menempel (Ctrl+Shift+V, Shift+Insert) ditangani browser dan xterm.js.
      if (combo === "Ctrl+Shift+V") {
        return false;
      }
      const action = combo === "Ctrl+Insert" ? "copy" : actionFor(shortcuts.current, combo);
      if (!action) {
        return true;
      }
      // Program layar penuh (nano, vim, less) memakai layar alternatif tanpa scrollback, dan punya arti sendiri untuk
      // tombol pencarian (Ctrl+F di vim dan less = halaman berikutnya), jadi tombolnya diteruskan ke server.
      if (action === "terminalSearch" && term.buffer.active.type === "alternate") {
        return true;
      }
      const down = event.type === "keydown";
      if (action === "copy") {
        event.preventDefault();
        if (down && term.hasSelection()) {
          navigator.clipboard.writeText(term.getSelection()).catch(onError);
        }
      } else if (action === "injectSudo" || action === "injectRoot") {
        // Tombol yang ditahan tidak boleh mengirim password berkali-kali.
        if (down && !event.repeat) {
          session.inject(action === "injectSudo" ? "sudo" : "root").catch(onError);
        }
      } else if (action === "terminalSearch") {
        if (down) {
          setSearching(true);
        }
      }
      // Shortcut global, misalnya membuka Kelola host atau memperbesar font, ditangani App.tsx.
      return false;
    });
    const resize = term.onResize(({ cols, rows }) => {
      if (!ended) {
        session.resize({ columns: cols, rows }).catch(onError);
      }
    });
    const onState = (next: TabState) => {
      ended = next.kind === "ended";
      if (disposed) {
        return;
      }
      setState(next.kind);
      onConnected(session, next.kind === "connected");
      if (next.kind === "ended") {
        onEnded(session, next.notice);
      }
    };
    const connect = () => {
      ended = false;
      setState("connecting");
      onEnded(session, null);
      let unacked = 0;
      const onOutput = (data: ArrayBuffer) => {
        if (disposed) {
          return;
        }
        term.write(new Uint8Array(data), () => {
          unacked += data.byteLength;
          if (unacked >= ACK_EVERY) {
            void session.ack(unacked);
            unacked = 0;
          }
        });
      };
      session
        .open({ columns: term.cols, rows: term.rows }, onOutput, onState)
        .catch((reason: unknown) =>
          onState({ kind: "ended", notice: { message: String(reason), severity: "error" } }),
        );
    };
    reconnect.current = connect;
    connect();

    return () => {
      disposed = true;
      observer.disconnect();
      element.removeEventListener("paste", onPaste, { capture: true });
      input.dispose();
      resize.dispose();
      void session.close();
      terminal.current = null;
      term.dispose();
    };
  }, [session, onError, onEnded, onConnected]);

  const { font, fontSize, scrollback } = settings;
  useEffect(() => {
    const term = terminal.current;
    if (term) {
      term.options.fontFamily = terminalFontFamily(font);
      term.options.fontSize = fontSize;
      term.options.scrollback = scrollback;
      // Tab tersembunyi dihitung ulang oleh ResizeObserver saat ditampilkan.
      if (host.current?.clientWidth) {
        fitter.current?.fit();
      }
    }
  }, [font, fontSize, scrollback]);

  /**
   * Renderer WebGL menggambar huruf di atas latar transparan tanpa anti-aliasing yang benar, sehingga semua huruf terlihat
   * tebal. Jadi latar transparan, termasuk saat ada gambar latar, memakai renderer DOM, dan WebGL hanya dipakai saat
   * latarnya penuh.
   */
  const transparent = settings.opacity < 100 || settings.terminalImage !== "none";

  // Setelah terminal dibuat: ganti tema tidak boleh membuat ulang terminal dan menghapus isinya.
  useEffect(() => {
    const term = terminal.current;
    if (theme && term) {
      term.options.allowTransparency = transparent;
      term.options.theme = transparent ? theme : { ...theme, background: theme.background?.slice(0, 7) };
    }
  }, [theme, transparent]);

  // Chromium membatasi jumlah context WebGL, jadi hanya tab aktif yang memakainya.
  useEffect(() => {
    const term = terminal.current;
    if (!active || !term) {
      return;
    }
    term.focus();
    if (transparent) {
      return;
    }
    const webgl = new WebglAddon();
    let disposed = false;
    const dispose = () => {
      // Saat tab ditutup, term.dispose() sudah lebih dulu membuang addon ini.
      if (!disposed && terminal.current === term) {
        disposed = true;
        webgl.dispose();
      }
    };
    webgl.onContextLoss(dispose); // Kembali ke renderer DOM.
    term.loadAddon(webgl);
    return dispose;
  }, [active, transparent]);

  return (
    <div className="terminal-pane" data-guarded={guarded || undefined} hidden={!active}>
      <div className="terminal-host" ref={host} />
      {searching && (
        <SearchBar
          onSearch={(text, direction, typing) =>
            direction === "next"
              ? (search.current?.findNext(text) ?? false)
              : (search.current?.findPrevious(text, { incremental: typing }) ?? false)
          }
          onClose={() => {
            setSearching(false);
            terminal.current?.clearSelection();
            terminal.current?.focus();
          }}
        />
      )}
      {pending !== null && (
        <PasteDialog
          text={pending}
          hostName={hostName}
          onAnswer={(accepted) => {
            setPending(null);
            if (accepted) {
              terminal.current?.paste(pending);
            }
            terminal.current?.focus();
          }}
        />
      )}
      {state === "connecting" && (
        <p className="connecting" role="status">
          {t.terminal.connecting(hostName)}
        </p>
      )}
      {state === "ended" && (
        <button
          type="button"
          className="button primary reconnect"
          onClick={() => {
            reconnect.current?.();
            terminal.current?.focus();
          }}
        >
          <Icon name="reconnect" />
          {t.terminal.reconnect}
        </button>
      )}
    </div>
  );
}
