import { type ReactNode, useEffect, useRef } from "react";
import { useMessages } from "./i18n";
import { type MaxButtonLook, setMaxButtonBounds, windowAction } from "./ipc";

interface Props {
  maximized: boolean;
  maxLook: MaxButtonLook;
  children: ReactNode;
}

/** Area kosongnya menyeret window lewat CSS `app-region: drag`, jadi dobel klik dan menu sistem ditangani Windows. */
export function TitleBar({ maximized, maxLook, children }: Props) {
  const t = useMessages();
  const maxButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const button = maxButton.current;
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
    <header className="titlebar">
      <span className="brand">termul_</span>
      {children}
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
    </header>
  );
}
