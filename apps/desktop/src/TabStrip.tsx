import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import { keepFocus } from "./keepFocus";
import { Menu } from "./Menu";
import { TAB_NUMBERS } from "./shortcuts";
import { startTabDrag } from "./tabDrag";
import { fittedTabs, fullInsertion } from "./tabs";

export interface TabLabel {
  id: number;
  name: string;
  icon: ReactNode;
  /** Ikonnya di menu kumpulan tab. */
  menuIcon: IconName;
}

interface Props {
  tabs: readonly TabLabel[];
  active: number;
  onSelect: (id: number) => void;
  onClose: (id: number) => void;
  onContextMenu: (id: number, at: { x: number; y: number }) => void;
  /** Tab `id` dipindah ke posisi sisip ini di antara semua tab. */
  onMove: (id: number, insertion: number) => void;
  /** Menu kumpulan tab ditutup, jadi fokus kembali ke terminal. */
  onMenuClosed: () => void;
}

/** Tempat untuk tombol kumpulan tab beserta jaraknya, dalam px. Lebar tombolnya di `.tab-more`. */
const MORE_WIDTH = 68;

/**
 * Bilah tab. Tab yang tidak muat dikumpulkan di menu di ujung kanan, dan tab aktif selalu tampil. Tab yang terkumpul
 * tetap ada di halaman tetapi tidak terlihat, supaya lebarnya bisa diukur.
 */
export function TabStrip({ tabs, active, onSelect, onClose, onContextMenu, onMove, onMenuClosed }: Props) {
  const t = useMessages();
  const strip = useRef<HTMLElement>(null);
  const [shown, setShown] = useState<readonly number[]>([]);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  /** Selama diseret susunannya tetap, karena posisi tab sudah diukur di awal. */
  const dragging = useRef(false);

  const arrange = () => {
    const element = strip.current;
    if (!element || dragging.current) {
      return;
    }
    const style = getComputedStyle(element);
    const available = element.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    const widths = [...element.querySelectorAll<HTMLElement>(".tab")].map((tab) => {
      const { marginLeft, marginRight } = getComputedStyle(tab);
      return tab.getBoundingClientRect().width + parseFloat(marginLeft) + parseFloat(marginRight);
    });
    const gap = parseFloat(style.columnGap) || 0;
    const index = tabs.findIndex(({ id }) => id === active);
    const next = fittedTabs(widths, gap, available, MORE_WIDTH, index).flatMap((fitted) => tabs[fitted]?.id ?? []);
    setShown((before) =>
      before.length === next.length && before.every((id, position) => id === next[position]) ? before : next,
    );
  };
  const latest = useRef(arrange);
  // Sebelum digambar, supaya tab baru tidak sempat berkedip di tempat yang salah.
  useLayoutEffect(() => {
    latest.current = arrange;
    arrange();
  });

  const ids = tabs.map(({ id }) => id).join();
  useEffect(() => {
    const element = strip.current;
    if (!element) {
      return;
    }
    // Lebar tab juga berubah saat font, ukuran font, atau gaya tab diganti.
    const observer = new ResizeObserver(() => latest.current());
    observer.observe(element);
    for (const tab of element.querySelectorAll(".tab")) {
      observer.observe(tab);
    }
    return () => observer.disconnect();
  }, [ids]);

  const collected = tabs.map((tab, index) => ({ tab, index })).filter(({ tab }) => !shown.includes(tab.id));
  return (
    <nav ref={strip} className="tabs tab-strip" aria-label={t.app.tabs}>
      {tabs.map((tab) => (
        <span
          key={tab.id}
          className={tab.id === active ? "tab active" : "tab"}
          data-collected={!shown.includes(tab.id) || undefined}
          onContextMenu={(event) => {
            event.preventDefault();
            onContextMenu(tab.id, { x: event.clientX, y: event.clientY });
          }}
        >
          <button
            type="button"
            onMouseDown={keepFocus}
            onPointerDown={(event) =>
              startTabDrag(event, {
                start: () => {
                  dragging.current = true;
                  onSelect(tab.id);
                },
                end: (insertion) => {
                  dragging.current = false;
                  const all = tabs.map(({ id }) => id);
                  const target = insertion === null ? null : fullInsertion(all, shown, tab.id, insertion);
                  if (target === null) {
                    latest.current();
                  } else {
                    onMove(tab.id, target);
                  }
                },
              })
            }
            onClick={() => onSelect(tab.id)}
          >
            {tab.icon}
            <span className="tab-name">{tab.name}</span>
          </button>
          <button type="button" aria-label={t.app.closeTab(tab.name)} onClick={() => onClose(tab.id)}>
            <Icon name="close" />
          </button>
        </span>
      ))}
      {collected.length > 0 && (
        <button
          type="button"
          className="tab-more"
          aria-label={t.app.moreTabs(collected.length)}
          aria-haspopup="menu"
          aria-expanded={!!menu}
          data-tip={t.app.moreTabs(collected.length)}
          onMouseDown={keepFocus}
          onClick={(event) => {
            const { left, bottom } = event.currentTarget.getBoundingClientRect();
            setMenu({ x: left, y: bottom + 2 });
          }}
        >
          {collected.length}
          <Icon name="chevron-down" />
        </button>
      )}
      {menu && collected.length > 0 && (
        <Menu
          label={t.app.moreTabs(collected.length)}
          at={menu}
          groups={[
            collected.map(({ tab, index }) => ({
              icon: tab.menuIcon,
              label: tab.name,
              keys: TAB_NUMBERS[index],
              run: () => onSelect(tab.id),
            })),
          ]}
          onClose={() => {
            setMenu(null);
            onMenuClosed();
          }}
        />
      )}
    </nav>
  );
}
