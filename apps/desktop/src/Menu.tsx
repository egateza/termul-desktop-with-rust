import { type KeyboardEvent, useLayoutEffect, useRef } from "react";
import { Icon, type IconName } from "./icons";

export interface MenuItem {
  icon: IconName;
  label: string;
  /** Shortcut yang ditampilkan di kanan. */
  keys?: string;
  danger?: boolean;
  run: () => void;
}

interface Props {
  label: string;
  /** Tiap kelompok dipisahkan garis. */
  groups: MenuItem[][];
  /** Posisi sudut kiri atas di window. Digeser kalau tidak muat. */
  at: { x: number; y: number };
  /** Dipanggil sebelum aksinya dijalankan, jadi tempat yang tepat untuk mengembalikan fokus. */
  onClose: () => void;
}

const MARGIN = 4;

/** Menu klik kanan. Memakai popover, jadi Esc dan klik di luar ditangani browser. */
export function Menu({ label, groups, at, onClose }: Props) {
  const menu = useRef<HTMLDivElement>(null);
  const { x, y } = at;

  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) {
      return;
    }
    if (!element.matches(":popover-open")) {
      element.showPopover();
    }
    const { offsetWidth, offsetHeight } = element;
    element.style.left = `${Math.max(MARGIN, Math.min(x, window.innerWidth - offsetWidth - MARGIN))}px`;
    element.style.top = `${Math.max(MARGIN, Math.min(y, window.innerHeight - offsetHeight - MARGIN))}px`;
    element.querySelector("button")?.focus();
  }, [x, y]);

  const onKey = (event: KeyboardEvent) => {
    // Tombol seperti Delete dan F5 milik panel di bawahnya tidak boleh ikut jalan.
    event.stopPropagation();
    const items = [...(menu.current?.querySelectorAll("button") ?? [])];
    const index = items.findIndex((item) => item === document.activeElement);
    const targets: Record<string, number> = {
      ArrowDown: (index + 1) % items.length,
      ArrowUp: (index <= 0 ? items.length : index) - 1,
      Home: 0,
      End: items.length - 1,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      event.preventDefault();
      items[target]?.focus();
    } else if (event.key === "Tab") {
      event.preventDefault();
      onClose();
    }
  };

  return (
    <div
      ref={menu}
      className="menu"
      role="menu"
      aria-label={label}
      popover="auto"
      onKeyDown={onKey}
      onToggle={(event) => {
        if (event.newState === "closed") {
          onClose();
        }
      }}
    >
      {groups
        .filter((items) => items.length > 0)
        .map((items, index) => (
          <div key={index} role="group">
            {items.map(({ icon, label: text, keys, danger, run }) => (
              <button
                key={text}
                type="button"
                role="menuitem"
                tabIndex={-1}
                className={danger ? "danger" : undefined}
                onClick={() => {
                  onClose();
                  run();
                }}
              >
                <Icon name={icon} />
                <span>{text}</span>
                {keys && <kbd>{keys}</kbd>}
              </button>
            ))}
          </div>
        ))}
    </div>
  );
}
