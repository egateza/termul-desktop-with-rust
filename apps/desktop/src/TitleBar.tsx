import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from "react";
import icon16 from "./assets/termul-16.png";
import icon24 from "./assets/termul-24.png";
import icon32 from "./assets/termul-32.png";
import { useMessages } from "./i18n";
import { type MaxButtonLook, setMaxButtonBounds, windowAction } from "./ipc";
import { isMac } from "./platform";

interface Props {
  maximized: boolean;
  maxLook: MaxButtonLook;
  children?: ReactNode;
  /** Di kiri tombol window. */
  badge: ReactNode;
  /** Tombol lipat panel host, tepat setelah wordmark. */
  sidebar: ReactNode;
}

/** Jeda kedip kursor wordmark, seperti kursor teks Windows. */
const BLINK_MS = 530;

/**
 * Kursor wordmark berkedip lewat timer, bukan animasi CSS: animasi CSS membuat WebView2 menggambar ulang setiap frame
 * (sekitar 430 kali per detik di layar 144 Hz) walaupun kursornya hanya berganti dua kali per detik.
 */
function useBlink(): boolean {
  const [on, setOn] = useState(true);
  useEffect(() => {
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    let timer: number | undefined;
    const start = () => {
      window.clearInterval(timer);
      setOn(true);
      if (!reduced.matches) {
        timer = window.setInterval(() => setOn((value) => !value), BLINK_MS);
      }
    };
    start();
    reduced.addEventListener("change", start);
    return () => {
      window.clearInterval(timer);
      reduced.removeEventListener("change", start);
    };
  }, []);
  return on;
}

/**
 * WebKit di macOS tidak mengenal `app-region`, jadi area kosong title bar menyeret window lewat Rust. Dobel klik
 * memperbesar window, seperti title bar native.
 */
function dragWindow(event: MouseEvent<HTMLElement>) {
  if (event.button !== 0 || (event.target as Element).closest("button, input")) {
    return;
  }
  void windowAction(event.detail === 2 ? "toggleMaximize" : "startDrag");
}

/**
 * Di Windows area kosongnya menyeret window lewat CSS `app-region: drag`, jadi dobel klik dan menu sistem ditangani
 * Windows. Di macOS tombol window-nya traffic light native, jadi tombol buatan sendiri tidak ditampilkan.
 */
export function TitleBar({ maximized, maxLook, children, badge, sidebar }: Props) {
  const t = useMessages();
  const maxButton = useRef<HTMLButtonElement>(null);
  const cursorOn = useBlink();

  useEffect(() => {
    const button = maxButton.current;
    // Snap Layouts hanya ada di Windows; di macOS tombol ini tidak dirender.
    if (!button) {
      return;
    }
    // Skala monitor bisa berubah tanpa ukuran CSS ikut berubah, jadi skalanya ikut dibandingkan.
    let last = "";
    const update = () => {
      const rect = button.getBoundingClientRect();
      const key = [rect.x, rect.y, rect.width, rect.height, window.devicePixelRatio].join();
      if (key !== last) {
        last = key;
        void setMaxButtonBounds(rect);
      }
    };
    let scale: MediaQueryList;
    const onScale = () => {
      update();
      watchScale();
    };
    const watchScale = () => {
      scale = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
      scale.addEventListener("change", onScale, { once: true });
    };
    update();
    watchScale();
    window.addEventListener("resize", update);
    // Tema bisa mengubah tinggi title bar tanpa mengubah ukuran window.
    const observer = new ResizeObserver(update);
    observer.observe(button);
    return () => {
      window.removeEventListener("resize", update);
      observer.disconnect();
      scale.removeEventListener("change", onScale);
    };
  }, []);

  return (
    <header className="titlebar" onMouseDown={isMac ? dragWindow : undefined}>
      {/* Seperti versi Java: ikon aplikasi lalu wordmark, dengan garis bawah amber yang berkedip seperti kursor. */}
      <span className="brand" role="img" aria-label="TermUL">
        <img src={icon16} srcSet={`${icon16} 1x, ${icon24} 1.5x, ${icon32} 2x`} alt="" draggable={false} />
        <span aria-hidden="true">
          termul<span className="brand-cursor" data-off={cursorOn ? undefined : ""}>_</span>
        </span>
      </span>
      {sidebar}
      {children}
      {badge}
      {!isMac && (
        <div className="window-buttons">
          <button type="button" aria-label={t.app.minimize} onClick={() => void windowAction("minimize")}>
            {""}
          </button>
          <button
            type="button"
            ref={maxButton}
            aria-label={maximized ? t.app.restore : t.app.maximize}
            className={`max ${maxLook}`}
            onClick={() => void windowAction("toggleMaximize")}
          >
            {maximized ? "" : ""}
          </button>
          <button
            type="button"
            aria-label={t.common.close}
            className="close"
            onClick={() => void windowAction("close")}
          >
            {""}
          </button>
        </div>
      )}
    </header>
  );
}
