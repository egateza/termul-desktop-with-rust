import { type CSSProperties, useCallback, useEffect, useRef, useState } from "react";
import {
  type Backdrop,
  type MaxButtonLook,
  setBackdrop,
  type SshTarget,
  sshSession,
  stressFlood,
  stressSession,
  type TerminalSession,
  windowReady,
} from "./ipc";
import { SshForm } from "./SshForm";
import { TerminalView } from "./TerminalView";
import { TitleBar } from "./TitleBar";
import { useThemes } from "./useThemes";

const BACKDROPS: { value: Backdrop; label: string }[] = [
  { value: "none", label: "Tanpa blur" },
  { value: "blur", label: "Blur" },
  { value: "acrylic", label: "Acrylic" },
  { value: "mica", label: "Mica" },
];

interface Tab {
  id: number;
  label: string;
  session: TerminalSession;
  /** Tab generator output, bukan server. */
  stress: boolean;
}

const stressTab = (id: number): Tab => ({
  id,
  label: `Uji ${id}`,
  session: stressSession(id),
  stress: true,
});

/** Layar uji Fase 0. Diganti UI sungguhan di M1-M3. */
export function App() {
  const [maximized, setMaximized] = useState(false);
  const [maxLook, setMaxLook] = useState<MaxButtonLook>("normal");
  const [startup, setStartup] = useState<number | null>(null);
  const [backdrop, setBackdropState] = useState<Backdrop>("none");
  const [opacity, setOpacity] = useState(70);
  const [tabs, setTabs] = useState(() => [stressTab(1)]);
  const [formOpen, setFormOpen] = useState(false);
  const [active, setActive] = useState(1);
  const [stats, setStats] = useState({ rate: 0, fps: 0, worst: 0 });
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const nextTab = useRef(2);
  const bytes = useRef(0);

  const report = useCallback((reason: unknown) => setError(String(reason)), []);
  const onBytes = useCallback((count: number) => {
    bytes.current += count;
  }, []);

  const { ready, theme, themes, problems, terminal, select, duplicate } = useThemes(report);

  useEffect(() => {
    if (!ready) {
      return;
    }
    windowReady((event) => {
      if (event.kind === "maximized") {
        setMaximized(event.value);
      } else {
        setMaxLook(event.value);
      }
    }).then(setStartup, report);
  }, [ready, report]);

  // Frame terlama lebih berarti daripada rata-rata FPS: di situlah UI terasa macet.
  useEffect(() => {
    let frames = 0;
    let worst = 0;
    let previous = performance.now();
    let since = previous;
    const tick = (now: number) => {
      frames += 1;
      worst = Math.max(worst, now - previous);
      previous = now;
      if (now - since >= 1000) {
        const seconds = (now - since) / 1000;
        setStats({
          rate: bytes.current / seconds / 1024 / 1024,
          fps: Math.round(frames / seconds),
          worst: Math.round(worst),
        });
        bytes.current = 0;
        frames = 0;
        worst = 0;
        since = now;
      }
      frame = requestAnimationFrame(tick);
    };
    let frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, []);

  const current = tabs.find((tab) => tab.id === active);
  const addTab = (create: (id: number) => Tab) => {
    const tab = create(nextTab.current++);
    setError(null);
    setTabs((existing) => [...existing, tab]);
    setActive(tab.id);
  };
  const connect = (target: SshTarget) => {
    setFormOpen(false);
    addTab((id) => ({
      id,
      label: `${target.username}@${target.host}`,
      session: sshSession(id, target),
      stress: false,
    }));
  };
  const closeTab = (id: number) => {
    setTabs((existing) => existing.filter((tab) => tab.id !== id));
    if (id === active) {
      const rest = tabs.filter((tab) => tab.id !== id);
      setActive(rest[rest.length - 1]?.id ?? 0);
    }
  };
  const copyTheme = () => {
    duplicate().then((path) => setNotice(path && `Edit tema ini di ${path}`), report);
  };
  const changeBackdrop = (value: string) => {
    const choice = BACKDROPS.find((item) => item.value === value);
    if (choice) {
      setBackdropState(choice.value);
      setBackdrop(choice.value).catch(report);
    }
  };

  return (
    <div className="app">
      <TitleBar maximized={maximized} maxLook={maxLook}>
        <nav className="tabs">
          {tabs.map(({ id, label }) => (
            <span key={id} className={id === active ? "tab active" : "tab"}>
              <button type="button" onClick={() => setActive(id)}>
                {label}
              </button>
              <button type="button" aria-label={`Tutup ${label}`} onClick={() => closeTab(id)}>
                ×
              </button>
            </span>
          ))}
          <button
            type="button"
            className="add"
            aria-label="Tab uji baru"
            onClick={() => addTab(stressTab)}
          >
            +
          </button>
        </nav>
      </TitleBar>

      <section className="toolbar">
        <button
          type="button"
          id="ssh"
          className="button primary"
          aria-expanded={formOpen}
          onClick={() => setFormOpen(!formOpen)}
        >
          Sambungkan SSH
        </button>
        <label>
          Tema
          <select
            id="theme"
            className="field"
            value={theme?.id ?? ""}
            onChange={(event) => {
              setNotice(null);
              select(event.target.value);
            }}
          >
            {[true, false].map((custom) => {
              const group = themes.filter((item) => item.custom === custom);
              return (
                group.length > 0 && (
                  <optgroup key={String(custom)} label={custom ? "Tema saya" : "Bawaan"}>
                    {group.map(({ id, name }) => (
                      <option key={id} value={id}>
                        {name}
                      </option>
                    ))}
                  </optgroup>
                )
              );
            })}
          </select>
        </label>
        <button type="button" id="copy-theme" className="button" onClick={copyTheme}>
          Salin tema
        </button>
        <label>
          Latar
          <select
            id="backdrop"
            className="field"
            value={backdrop}
            onChange={(event) => changeBackdrop(event.target.value)}
          >
            {BACKDROPS.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          Opasitas terminal
          <input
            id="opacity"
            type="range"
            min={0}
            max={100}
            value={opacity}
            onChange={(event) => setOpacity(Number(event.target.value))}
          />
          {opacity}%
        </label>
        <button
          type="button"
          id="flood"
          className="button"
          disabled={!current?.stress}
          onClick={() => stressFlood(active).catch(report)}
        >
          Output deras
        </button>
        <button
          type="button"
          id="stop"
          className="button danger"
          disabled={!current}
          onClick={() => current?.session.input("\u0003").catch(report)}
        >
          Stop (Ctrl+C)
        </button>
      </section>

      {formOpen && <SshForm onConnect={connect} />}

      <main style={{ "--terminal-opacity": `${opacity}%` } as CSSProperties}>
        {tabs.map(({ id, session }) => (
          <TerminalView
            key={id}
            session={session}
            active={id === active}
            theme={terminal}
            onBytes={onBytes}
            onError={report}
          />
        ))}
      </main>

      <footer>
        {error && <span role="alert">{error}</span>}
        {problems.map(({ file, message }) => (
          <span key={file} role="alert">
            {file}: {message}
          </span>
        ))}
        {notice && <span className="notice">{notice}</span>}
        <span>Siap dalam {startup ?? "…"} ms</span>
        <span id="stats">
          {stats.rate.toFixed(1)} MB/s · {stats.fps} fps · frame terlama {stats.worst} ms
        </span>
      </footer>
    </div>
  );
}
