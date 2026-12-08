import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";
import { type ITheme, Terminal } from "@xterm/xterm";
import { useEffect, useRef, useState } from "react";
import type { TabState, TerminalSession } from "./ipc";

/** Konfirmasi digabung supaya tidak ada satu IPC per potongan. Harus jauh di bawah MAX_IN_FLIGHT di Rust. */
const ACK_EVERY = 128 * 1024;

/** Ctrl+Shift+C atau Ctrl+Insert. Menempel (Ctrl+Shift+V, Shift+Insert) sudah ditangani browser dan xterm.js. */
function copyKey(event: KeyboardEvent): boolean {
  const { ctrlKey, shiftKey, altKey, code } = event;
  return ctrlKey && !altKey && (shiftKey ? code === "KeyC" : code === "Insert");
}

interface Props {
  /** Harus nilai yang sama selama tab hidup: nilai baru berarti terminal baru. */
  session: TerminalSession;
  active: boolean;
  theme: ITheme | undefined;
  onError: (reason: unknown) => void;
}

export function TerminalView({ session, active, theme, onError }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal>(null);
  const reconnect = useRef<() => void>(null);
  const [state, setState] = useState<TabState | "connecting">("connecting");

  useEffect(() => {
    const element = host.current;
    if (!element) {
      return;
    }
    const term = new Terminal({
      allowTransparency: true,
      fontFamily: '"Cascadia Mono", Consolas, monospace',
      fontSize: 14,
      scrollback: 10_000,
      // Bawaannya membuka link OSC 8 dari server. Link belum didukung, jadi tidak melakukan apa pun.
      linkHandler: { activate: () => undefined },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(element);
    terminal.current = term;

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
      return !(event.ctrlKey && event.shiftKey && event.code === "KeyV");
    });
    const resize = term.onResize(({ cols, rows }) => {
      if (!ended) {
        session.resize({ columns: cols, rows }).catch(onError);
      }
    });
    const onState = (next: TabState) => {
      ended = next === "ended";
      if (!disposed) {
        setState(next);
      }
    };
    const connect = () => {
      ended = false;
      setState("connecting");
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
        .catch((reason: unknown) => {
          onState("ended");
          onError(reason);
        });
    };
    reconnect.current = connect;
    connect();

    return () => {
      disposed = true;
      observer.disconnect();
      input.dispose();
      resize.dispose();
      void session.close();
      terminal.current = null;
      term.dispose();
    };
  }, [session, onError]);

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
    <div className="terminal-pane" hidden={!active}>
      <div className="terminal-host" ref={host} />
      {state === "ended" && (
        <button
          type="button"
          className="button primary reconnect"
          onClick={() => {
            reconnect.current?.();
            terminal.current?.focus();
          }}
        >
          Sambung lagi (Enter)
        </button>
      )}
    </div>
  );
}
