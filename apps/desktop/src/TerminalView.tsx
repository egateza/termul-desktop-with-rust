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

/** Konfirmasi digabung supaya tidak ada satu IPC per potongan. Harus jauh di bawah MAX_IN_FLIGHT di Rust. */
const ACK_EVERY = 128 * 1024;

/** Ctrl+Shift+C atau Ctrl+Insert. Menempel (Ctrl+Shift+V, Shift+Insert) sudah ditangani browser dan xterm.js. */
function copyKey(event: KeyboardEvent): boolean {
  const { ctrlKey, shiftKey, altKey, code } = event;
  return ctrlKey && !altKey && (shiftKey ? code === "KeyC" : code === "Insert");
}

function fontFamily(font: string): string {
  const fallback = '"Cascadia Mono", Consolas, monospace';
  return font ? `"${font}", ${fallback}` : fallback;
}

interface Props {
  /** Harus nilai yang sama selama tab hidup: nilai baru berarti terminal baru. */
  session: TerminalSession;
  active: boolean;
  theme: ITheme | undefined;
  settings: Settings;
  hostName: string;
  /** Host sensitif: berbingkai merah, dan paste yang bisa langsung berjalan dikonfirmasi dulu. */
  guarded: boolean;
  onError: (reason: unknown) => void;
  /** `null` = mulai menyambung lagi. */
  onEnded: (session: TerminalSession, notice: SessionNotice | null) => void;
}

export function TerminalView(props: Props) {
  const { session, active, theme, settings, hostName, guarded, onError, onEnded } = props;
  const t = useMessages();
  const host = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal>(null);
  const fitter = useRef<FitAddon>(null);
  const search = useRef<SearchAddon>(null);
  const reconnect = useRef<() => void>(null);
  const guardedNow = useRef(guarded);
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
    term.attachCustomKeyEventHandler((event) => {
      if (copyKey(event)) {
        event.preventDefault();
        if (event.type === "keydown" && term.hasSelection()) {
          navigator.clipboard.writeText(term.getSelection()).catch(onError);
        }
        return false;
      }
      if (!event.ctrlKey || !event.shiftKey || event.altKey) {
        return true;
      }
      const injected = { KeyP: "sudo", KeyR: "root" } as const;
      if (event.code === "KeyP" || event.code === "KeyR") {
        // Tombol yang ditahan tidak boleh mengirim password berkali-kali.
        if (event.type === "keydown" && !event.repeat) {
          session.inject(injected[event.code]).catch(onError);
        }
        return false;
      }
      if (event.code === "KeyF") {
        if (event.type === "keydown") {
          setSearching(true);
        }
        return false;
      }
      // Ctrl+Shift+V ditangani browser, dan Ctrl+Shift+H membuka pengelola host di App.tsx.
      return event.code !== "KeyV" && event.code !== "KeyH";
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
  }, [session, onError, onEnded]);

  const { font, fontSize, scrollback } = settings;
  useEffect(() => {
    const term = terminal.current;
    if (term) {
      term.options.fontFamily = fontFamily(font);
      term.options.fontSize = fontSize;
      term.options.scrollback = scrollback;
      // Tab tersembunyi dihitung ulang oleh ResizeObserver saat ditampilkan.
      if (host.current?.clientWidth) {
        fitter.current?.fit();
      }
    }
  }, [font, fontSize, scrollback]);

  // Setelah terminal dibuat: ganti tema tidak boleh membuat ulang terminal dan menghapus isinya.
  useEffect(() => {
    if (theme && terminal.current) {
      terminal.current.options.theme = theme;
    }
  }, [theme]);

  // Chromium membatasi jumlah context WebGL, jadi hanya tab aktif yang memakainya.
  useEffect(() => {
    const term = terminal.current;
    if (!active || !term) {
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
    term.focus();
    return dispose;
  }, [active]);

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
