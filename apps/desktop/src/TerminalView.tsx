import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebglAddon } from "@xterm/addon-webgl";
import { type IDisposable, type ITheme, Terminal } from "@xterm/xterm";
import { useEffect, useRef, useState } from "react";
import { ringBell } from "./bell";
import { ConfirmDialog } from "./ConfirmDialog";
import { isEmptyPrompt, isExitCommand } from "./exitGuard";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { InjectButton } from "./InjectButton";
import { clipboardText, type InjectKind, nativeDialogOpen, type PromptKind, type SessionNotice, type Settings, type TabState, type TerminalSession } from "./ipc";
import { keepFocus } from "./keepFocus";
import { PasteDialog } from "./PasteDialog";
import { passwordPrompt } from "./passwordPrompt";
import { delayBefore } from "./reconnect";
import { runsImmediately } from "./paste";
import { SearchBar } from "./SearchBar";
import {
  dispose,
  findWithoutSelection,
  markActive,
  type SearchCursor,
  type SearchResults,
  searchDecorations,
} from "./search";
import { SnippetButton } from "./SnippetButton";
import { SnippetMenu } from "./SnippetMenu";
import { useSymbolFont } from "./symbolFont";
import { ignoreAltSelect, ignoreClickJitter, rightClickCopyPaste, WORD_SEPARATOR } from "./selection";
import { SensitiveLock } from "./sensitiveLock";
import { actionFor, type Action, CLOSE_WINDOW, comboOf, isGlobal, tabNumberOf } from "./shortcuts";
import { terminalFontFamily } from "./theme";

/** Konfirmasi digabung supaya tidak ada satu IPC per potongan. Harus jauh di bawah MAX_IN_FLIGHT di Rust. */
const ACK_EVERY = 128 * 1024;

/** Isi baris tempat kursor berada, juga saat user sedang menggulir ke atas. */
function cursorLine(term: Terminal): string | undefined {
  const buffer = term.buffer.active;
  return buffer.getLine(buffer.baseY + buffer.cursorY)?.translateToString(true);
}

interface Props {
  /** Harus nilai yang sama selama tab hidup: nilai baru berarti terminal baru. */
  session: TerminalSession;
  active: boolean;
  theme: ITheme | undefined;
  settings: Settings;
  /** Shortcut yang berlaku; boleh berubah selama tab hidup. */
  shortcuts: Readonly<Record<Action, string>>;
  hostName: string;
  /** Bertambah setiap kali user meminta sambung ulang; sesi yang masih tersambung diganti sesi baru. */
  reconnects: number;
  /**
   * Host sensitif: berbingkai merah, paste yang bisa langsung berjalan dikonfirmasi dulu, dan terminal terkunci sampai
   * Enter setelah user kembali dari tab atau aplikasi lain.
   */
  guarded: boolean;
  onError: (reason: unknown) => void;
  onNotify: (text: string) => void;
  onSettings: (change: Partial<Settings>) => void;
  onOpenSnippets: () => void;
  /** `null` = mulai menyambung lagi. */
  onEnded: (session: TerminalSession, notice: SessionNotice | null) => void;
  onConnected: (session: TerminalSession, connected: boolean) => void;
  /** OS host baru terdeteksi. */
  onHostChanged: () => void;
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
  // Dibaca saat bell datang; pilihannya boleh berubah selama tab hidup.
  const bell = useRef(settings);
  bell.current = settings;
  /** 0 = tertutup. Naik setiap Ctrl+F, supaya kolom pencarian yang sudah terbuka difokuskan lagi. */
  const [searching, setSearching] = useState(0);
  const [results, setResults] = useState<SearchResults | null>(null);
  const searchCase = useRef(false);
  /** Posisi hasil pencarian yang aktif; hasilnya tidak dibiarkan terseleksi (`findWithoutSelection`). */
  const searchCursor = useRef<SearchCursor | null>(null);
  /** Sorotan hasil yang aktif (`markActive`). */
  const activeMark = useRef<IDisposable[]>([]);
  const [snippets, setSnippets] = useState(false);
  const [pending, setPending] = useState<string | null>(null);
  /**
   * Sambung ulang sendiri setelah koneksi putus: percobaan ke berapa, sisa hitung mundur dalam detik (0 = sedang
   * mencoba), dan alasan gagal terakhir. `null` = tidak sedang menyambung ulang sendiri.
   */
  const [retry, setRetry] = useState<{ attempt: number; wait: number; error: string } | null>(null);
  /** Tombol yang menunggu konfirmasi keluar dari sesi. */
  const [exitAsk, setExitAsk] = useState<"enter" | "ctrlD" | null>(null);
  const [state, setState] = useState<TabState["kind"] | "connecting">("connecting");
  /** Password yang sedang diminta di baris kursor. */
  const [prompt, setPrompt] = useState<PromptKind | null>(null);
  const [lock] = useState(() => new SensitiveLock());
  const [locked, setLocked] = useState(false);
  /** Selama terminal ditinggalkan, user sempat memegang tab lain atau aplikasi lain. */
  const contextChanged = useRef(false);

  // Dibaca saat menempel dan saat kembali ke terminal: host bisa diubah sensitif atau tidak selagi tab terbuka.
  useEffect(() => {
    guardedNow.current = guarded;
    if (!guarded && lock.locked) {
      lock.unlock();
      setLocked(false);
    }
  }, [guarded, lock]);

  // Nilai awal tidak dihitung: tab yang baru dibuka adalah pilihan sadar user.
  const activeSeen = useRef(active);
  useEffect(() => {
    if (active !== activeSeen.current && !active) {
      lock.left(Date.now());
      contextChanged.current = true;
    }
    activeSeen.current = active;
  }, [active, lock]);

  useEffect(() => {
    const element = host.current;
    if (!element) {
      return;
    }
    const term = new Terminal({
      allowTransparency: true,
      // Bawaannya membuka link OSC 8 dari server. Link belum didukung, jadi tidak melakukan apa pun.
      linkHandler: { activate: () => undefined },
      wordSeparator: WORD_SEPARATOR,
      // Bawaannya Alt+klik mengirim tombol panah ke server untuk memindah kursor prompt.
      altClickMovesCursor: false,
      // Sorotan hasil pencarian memakai `registerDecoration`, yang masih berstatus proposed di xterm.
      allowProposedApi: true,
    });
    const fit = new FitAddon();
    const finder = new SearchAddon();
    term.loadAddon(fit);
    term.loadAddon(finder);
    term.open(element);
    terminal.current = term;
    fitter.current = fit;
    search.current = finder;
    // Hanya terkirim kalau pencariannya memakai sorotan (`searchDecorations`).
    finder.onDidChangeResults(({ resultIndex, resultCount }) =>
      setResults({ index: resultIndex, count: resultCount }),
    );

    /** Di host sensitif, teks yang langsung berjalan ditahan dulu untuk dikonfirmasi. `true` = ditahan. */
    const holdPaste = (text: string) => {
      if (guardedNow.current && runsImmediately(text)) {
        setPending(text);
        return true;
      }
      return false;
    };
    // Tahap capture: sebelum xterm.js mengirimnya ke server.
    const onPaste = (event: ClipboardEvent) => {
      if (holdPaste(event.clipboardData?.getData("text/plain") ?? "")) {
        event.preventDefault();
        event.stopPropagation();
      }
    };
    element.addEventListener("paste", onPaste, { capture: true });
    const stopRightClick = rightClickCopyPaste(term, element, {
      copy: (text) => navigator.clipboard.writeText(text).catch(onError),
      paste: () =>
        clipboardText().then((text) => {
          if (text && !holdPaste(text)) {
            term.paste(text);
          }
        }, onError),
    });
    // Sebelum `ignoreClickJitter`, supaya klik pengganti tanpa Alt juga diperiksa di sana.
    const stopAltSelect = ignoreAltSelect(element);
    const stopJitter = ignoreClickJitter(term, element);

    // Kunci host sensitif dihitung dari fokus terminal, seperti versi Java: sidebar, bar pencarian, dan dialog di
    // halaman tidak mengunci; tab lain (lihat efek `active`) dan aplikasi lain mengunci.
    let visit = 0;
    const onTerminalBlur = () => lock.left(Date.now());
    const onTerminalFocus = () => {
      visit += 1;
      const now = lock.returned(Date.now(), guardedNow.current, contextChanged.current);
      contextChanged.current = false;
      setLocked(now);
      if (now) {
        setSnippets(false);
      }
    };
    const onWindowBlur = () => {
      const mine = visit;
      // Dialog native aplikasi ini (password, pilih file) juga membuat window kehilangan fokus.
      nativeDialogOpen().then((open) => {
        if (!open && mine === visit) {
          contextChanged.current = true;
        }
      }, onError);
    };
    const textarea = term.textarea;
    textarea?.addEventListener("blur", onTerminalBlur);
    textarea?.addEventListener("focus", onTerminalFocus);
    window.addEventListener("blur", onWindowBlur);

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
    let live = false;
    let disposed = false;
    const input = term.onData((data) => {
      // Termasuk paste dan laporan mouse: selama terkunci tidak ada yang sampai ke server.
      if (lock.locked) {
        return;
      }
      if (!ended) {
        session.input(data).catch(onError);
      } else if (data === "\r") {
        connectNow();
      }
    });
    // Terminal lokal tidak punya password tersimpan. Paling banyak sekali per frame, setelah output selesai diproses.
    const promptEvents = session.inject && term.onWriteParsed(() => setPrompt(passwordPrompt(cursorLine(term))));
    const bellEvents = term.onBell(() => ringBell(bell.current, onError));
    // `false` = xterm.js tidak meneruskan tombol ini ke server.
    term.attachCustomKeyEventHandler((event) => {
      const combo = comboOf(event);
      if (lock.locked) {
        if (event.type === "keydown") {
          const action = actionFor(shortcuts.current, combo);
          const appShortcut =
            combo === CLOSE_WINDOW || tabNumberOf(combo) !== null || (action !== null && isGlobal(action));
          const verdict = lock.onKey(combo, appShortcut);
          if (verdict === "unlock") {
            setLocked(false);
          }
          // Shortcut aplikasi ditangani App.tsx; tombol lain dicegah, termasuk keypress dan paste dari Ctrl+V.
          if (verdict !== "pass") {
            event.preventDefault();
          }
        }
        return false;
      }
      // Menempel (Ctrl+Shift+V, Shift+Insert) ditangani browser dan xterm.js. Alt+F4 dan Ctrl+1..9 ditangani App.tsx;
      // tanpa ini xterm.js mengirimnya ke server dan membatalkan event-nya.
      if (combo === "Ctrl+Shift+V" || combo === CLOSE_WINDOW || tabNumberOf(combo) !== null) {
        return false;
      }
      // Seperti versi Java: `exit` atau `logout` lalu Enter, dan Ctrl+D di prompt kosong, ditanyakan dulu. Terminal lokal
      // tidak ditanya, karena menjalankannya ulang semudah menekan Enter.
      const exitKey = combo === "Enter" || combo === "NumpadEnter" ? "enter" : combo === "Ctrl+D" ? "ctrlD" : null;
      if (exitKey && live && session.kind === "ssh" && event.type === "keydown" && term.buffer.active.type === "normal") {
        const line = cursorLine(term);
        if (exitKey === "enter" ? isExitCommand(line) : isEmptyPrompt(line)) {
          // Juga mencegah keypress, yang membuat xterm.js tetap mengirim Enter.
          event.preventDefault();
          setExitAsk(exitKey);
          return false;
        }
      }
      const action = combo === "Ctrl+Insert" ? "copy" : actionFor(shortcuts.current, combo);
      if (!action) {
        return true;
      }
      const inject = session.inject;
      // Terminal lokal tidak punya password tersimpan, jadi tombolnya sampai ke shell seperti biasa.
      if ((action === "injectSudo" || action === "injectRoot") && !inject) {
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
        if (down && !event.repeat && inject) {
          inject(action === "injectSudo" ? "sudo" : "root").catch(onError);
        }
      } else if (action === "terminalSearch") {
        if (down) {
          setSearching((request) => request + 1);
        }
      } else if (action === "snippetMenu") {
        // Kalau menunya terbuka tetapi fokus ada di terminal, shortcut yang sama menutupnya.
        if (down && !event.repeat) {
          setSnippets((open) => !open);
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
    // Sambung ulang memakai id tab yang sama, dan sesi lama masih bisa mengirim output atau "ended" sesudahnya.
    let generation = 0;
    // Sambung ulang sendiri, seperti versi Java (lihat `delayBefore`). 0 = tidak sedang menyambung ulang sendiri.
    let attempt = 0;
    let retryTimer = 0;
    let lastError = "";
    const stopRetry = () => {
      attempt = 0;
      window.clearTimeout(retryTimer);
      setRetry(null);
    };
    const tryAgain = () => {
      window.clearTimeout(retryTimer);
      attempt += 1;
      setRetry({ attempt, wait: 0, error: lastError });
      connect();
    };
    const countdown = (seconds: number) => {
      if (disposed) {
        return;
      }
      if (seconds <= 0) {
        tryAgain();
        return;
      }
      setRetry({ attempt: attempt + 1, wait: seconds, error: lastError });
      retryTimer = window.setTimeout(() => countdown(seconds - 1), 1000);
    };
    /** Enter, tombol, atau Ctrl+F5: selama hitung mundur langsung mencoba lagi tanpa menunggu. */
    const connectNow = () => (attempt > 0 ? tryAgain() : connect());
    const onState = (next: TabState) => {
      if (next.kind === "os") {
        props.onHostChanged();
        return;
      }
      ended = next.kind === "ended";
      live = next.kind === "connected";
      if (disposed) {
        return;
      }
      setState(next.kind);
      onConnected(session, next.kind === "connected");
      if (next.kind === "connected") {
        stopRetry();
        return;
      }
      lastError = next.notice.message;
      if (next.lost && attempt === 0) {
        tryAgain();
        return;
      }
      if (attempt > 0) {
        // Host key yang berubah tidak dicoba lagi: koneksinya ditolak dengan sengaja.
        const delay = next.notice.severity === "security" ? null : delayBefore(attempt + 1);
        if (delay !== null) {
          countdown(delay);
          return;
        }
        stopRetry();
      }
      onEnded(session, next.notice);
    };
    const connect = () => {
      const mine = ++generation;
      ended = false;
      live = false;
      setState("connecting");
      setPrompt(null);
      onConnected(session, false);
      onEnded(session, null);
      let unacked = 0;
      const onOutput = (data: ArrayBuffer) => {
        if (disposed || mine !== generation) {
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
      const onMyState = (next: TabState) => {
        if (mine === generation) {
          onState(next);
        }
      };
      session
        .open({ columns: term.cols, rows: term.rows }, onOutput, onMyState)
        .catch((reason: unknown) =>
          onMyState({ kind: "ended", notice: { message: String(reason), severity: "error" }, lost: false }),
        );
    };
    reconnect.current = connectNow;
    connect();

    return () => {
      disposed = true;
      window.clearTimeout(retryTimer);
      observer.disconnect();
      element.removeEventListener("paste", onPaste, { capture: true });
      stopAltSelect();
      stopJitter();
      stopRightClick();
      textarea?.removeEventListener("blur", onTerminalBlur);
      textarea?.removeEventListener("focus", onTerminalFocus);
      window.removeEventListener("blur", onWindowBlur);
      input.dispose();
      resize.dispose();
      bellEvents.dispose();
      promptEvents?.dispose();
      void session.close();
      terminal.current = null;
      term.dispose();
    };
  }, [session, onError, onEnded, onConnected, lock]);

  // Nilai awal sudah tersambung saat terminal dibuat; hanya kenaikan sesudahnya yang menyambung ulang.
  const { reconnects } = props;
  const reconnectsSeen = useRef(reconnects);
  useEffect(() => {
    if (reconnects !== reconnectsSeen.current) {
      reconnectsSeen.current = reconnects;
      reconnect.current?.();
    }
  }, [reconnects]);

  const { font, fontSize, scrollback } = settings;
  const symbols = useSymbolFont();
  useEffect(() => {
    const term = terminal.current;
    if (term) {
      term.options.fontFamily = terminalFontFamily(font, symbols);
      term.options.fontSize = fontSize;
      term.options.scrollback = scrollback;
      // Tab tersembunyi dihitung ulang oleh ResizeObserver saat ditampilkan.
      if (host.current?.clientWidth) {
        fitter.current?.fit();
      }
    }
  }, [font, fontSize, scrollback, symbols]);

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

  const closeSnippets = () => {
    setSnippets(false);
    terminal.current?.focus();
  };
  const injectPrompted = (kind: InjectKind, user?: string) => {
    // Disembunyikan sampai ada output berikutnya: klik kedua akan mengetik password di shell, terlihat di layar.
    setPrompt(null);
    const offerAgain = () => {
      const term = terminal.current;
      if (term) {
        setPrompt(passwordPrompt(cursorLine(term)));
      }
    };
    session
      .inject?.(kind, user)
      .then((sent) => !sent && offerAgain())
      .catch((reason: unknown) => {
        offerAgain();
        onError(reason);
      });
    terminal.current?.focus();
  };
  // Snippet hanya bisa dikirim ke sesi yang tersambung.
  const showSnippetButton = settings.snippetButton && state === "connected";

  return (
    <div className="terminal-pane" data-guarded={guarded || undefined} hidden={!active}>
      <div className="terminal-host" ref={host} />
      {searching > 0 && (
        <SearchBar
          request={searching}
          results={results}
          onSearch={(text, direction, typing, caseSensitive) => {
            // Addon menyimpan hasil per kata, tanpa melihat opsi ini, jadi hasil lamanya dibuang dulu.
            if (searchCase.current !== caseSensitive) {
              searchCase.current = caseSensitive;
              search.current?.clearDecorations();
            }
            const term = terminal.current;
            const finder = search.current;
            if (!term || !finder) {
              return false;
            }
            const decorations = searchDecorations(theme);
            const options = { caseSensitive, decorations };
            const { found, cursor } = findWithoutSelection(term, searchCursor.current, () =>
              direction === "next"
                ? finder.findNext(text, options)
                : finder.findPrevious(text, { ...options, incremental: typing }),
            );
            searchCursor.current = cursor;
            finder.clearActiveDecoration();
            dispose(activeMark.current);
            activeMark.current = cursor
              ? markActive(term, cursor, {
                  background: decorations.activeMatchBackground,
                  border: decorations.activeMatchBorder,
                })
              : [];
            return found;
          }}
          onClose={() => {
            setSearching(0);
            setResults(null);
            searchCursor.current = null;
            dispose(activeMark.current);
            activeMark.current = [];
            search.current?.clearDecorations();
            terminal.current?.focus();
          }}
        />
      )}
      {showSnippetButton && (
        <SnippetButton
          corner={settings.snippetCorner}
          open={snippets}
          onToggle={() => (snippets ? closeSnippets() : setSnippets(true))}
          onManage={props.onOpenSnippets}
          onCorner={(snippetCorner) => props.onSettings({ snippetCorner })}
          onHide={() => {
            props.onSettings({ snippetButton: false });
            props.onNotify(t.snippets.fabHidden(props.shortcuts.snippetMenu));
          }}
        />
      )}
      {prompt && state === "connected" && !locked && (
        <InjectButton
          key={prompt}
          prompt={prompt}
          choices={session.injectChoices}
          onInject={injectPrompted}
          onError={onError}
          onClose={() => terminal.current?.focus()}
        />
      )}
      {snippets && (
        <SnippetMenu
          tab={session.id}
          corner={showSnippetButton ? settings.snippetCorner : undefined}
          bracketedPaste={() => terminal.current?.modes.bracketedPasteMode ?? false}
          onNotify={props.onNotify}
          onError={onError}
          onManage={() => {
            setSnippets(false);
            props.onOpenSnippets();
          }}
          onClose={closeSnippets}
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
      {exitAsk !== null && (
        <ConfirmDialog
          title={t.terminal.exitTitle}
          body={t.terminal.exitBody(hostName)}
          accept={t.terminal.exitAccept}
          onAnswer={(accepted) => {
            setExitAsk(null);
            // Batal setelah `exit`: Ctrl+U mengosongkan baris perintah, seperti versi Java.
            const data = accepted ? (exitAsk === "enter" ? "\r" : "\x04") : exitAsk === "enter" ? "\x15" : "";
            if (data) {
              session.input(data).catch(onError);
            }
            terminal.current?.focus();
          }}
        />
      )}
      {retry && retry.wait > 0 ? (
        <div className="connecting reconnecting" role="status">
          <span>{t.terminal.reconnectRetry(retry.error, retry.wait)}</span>
          <button
            type="button"
            className="button primary"
            onClick={() => {
              reconnect.current?.();
              terminal.current?.focus();
            }}
          >
            <Icon name="reconnect" />
            {t.terminal.reconnectNow}
          </button>
        </div>
      ) : retry ? (
        <p className="connecting" role="status">
          {retry.attempt === 1
            ? t.terminal.reconnectLost(hostName)
            : t.terminal.reconnectAttempt(hostName, retry.attempt)}
        </p>
      ) : (
        state === "connecting" && (
          <p className="connecting" role="status">
            {session.kind === "local" ? t.terminal.starting(hostName) : t.terminal.connecting(hostName)}
          </p>
        )
      )}
      {locked && (
        <div
          className="sensitive-lock"
          role="alertdialog"
          aria-label={t.terminal.lockTitle}
          // Fokus tetap di terminal, supaya Enter sampai ke handler tombolnya.
          onMouseDown={keepFocus}
        >
          <div className="sensitive-lock-card">
            <strong>{t.terminal.lockTitle}</strong>
            <p>{t.terminal.lockHint(hostName)}</p>
            <button
              type="button"
              className="button primary"
              onClick={() => {
                lock.unlock();
                setLocked(false);
                terminal.current?.focus();
              }}
            >
              {t.terminal.lockUnlock}
            </button>
          </div>
        </div>
      )}
      {state === "ended" && !retry && (
        <button
          type="button"
          className="button primary reconnect"
          onClick={() => {
            reconnect.current?.();
            terminal.current?.focus();
          }}
        >
          <Icon name="reconnect" />
          {session.kind === "local" ? t.terminal.restart : t.terminal.reconnect}
        </button>
      )}
    </div>
  );
}
