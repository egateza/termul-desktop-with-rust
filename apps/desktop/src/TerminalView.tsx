import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";
import { type ITheme, Terminal } from "@xterm/xterm";
import { useEffect, useRef } from "react";
import type { TerminalSession } from "./ipc";

/** Konfirmasi digabung supaya tidak ada satu IPC per potongan. Harus jauh di bawah MAX_IN_FLIGHT di Rust. */
const ACK_EVERY = 128 * 1024;

interface Props {
  /** Harus nilai yang sama selama tab hidup: nilai baru berarti terminal baru. */
  session: TerminalSession;
  active: boolean;
  theme: ITheme | undefined;
  onBytes: (bytes: number) => void;
  onError: (reason: unknown) => void;
}

export function TerminalView({ session, active, theme, onBytes, onError }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal>(null);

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

    const input = term.onData((data) => void session.input(data).catch(onError));
    const resize = term.onResize(({ cols, rows }) => {
      session.resize({ columns: cols, rows }).catch(onError);
    });
    let unacked = 0;
    const onOutput = (data: ArrayBuffer) => {
      term.write(new Uint8Array(data), () => {
        onBytes(data.byteLength);
        unacked += data.byteLength;
        if (unacked >= ACK_EVERY) {
          void session.ack(unacked);
          unacked = 0;
        }
      });
    };
    session.open({ columns: term.cols, rows: term.rows }, onOutput).catch(onError);

    return () => {
      observer.disconnect();
      input.dispose();
      resize.dispose();
      void session.close();
      terminal.current = null;
      term.dispose();
    };
  }, [session, onBytes, onError]);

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
    </div>
  );
}
