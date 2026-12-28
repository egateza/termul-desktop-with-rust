import type { PointerEvent as ReactPointerEvent } from "react";
import { flushSync } from "react-dom";
import { trackDrag } from "./pointerDrag";
import { dragLayout } from "./tabs";

/** Sejauh ini (px) di atas atau di bawah bilah tab, melepas tab berarti batal. */
const CANCEL_DISTANCE = 40;
/** Sama dengan `transition` di `.tab-strip[data-sorting]`. */
const SLIDE_MS = 160;

interface Options {
  /** Tab mulai bergerak. */
  start: () => void;
  /** Dilepas di posisi sisip ini, dari 0 sampai banyaknya tab. */
  drop: (insertion: number) => void;
}

/**
 * Menyeret tab untuk mengubah urutannya. Dipanggil di `onPointerDown` tab di dalam `.tab-strip`. Tab-nya mengikuti
 * pointer dan tab lain bergeser memberi tempat, tetapi urutannya baru berubah saat dilepas.
 *
 * Digeser dengan `left`, bukan `translate`: `translate` membuat stacking context, dan latar tab bergaya browser akan
 * menutupi tab lain.
 */
export function startTabDrag(event: ReactPointerEvent, { start, drop }: Options): void {
  const tab = event.currentTarget.closest<HTMLElement>(".tab");
  const strip = tab?.closest<HTMLElement>(".tab-strip");
  if (!tab || !strip) {
    return;
  }
  const tabsNow = () => [...strip.querySelectorAll<HTMLElement>(".tab")];
  const tabs = tabsNow();
  const from = tabs.indexOf(tab);
  const bounds = tabs.map((element) => element.getBoundingClientRect());
  const origin = event.clientX + strip.scrollLeft;
  let started = false;
  let insertion = from;

  const place = (shifts: readonly number[]) => {
    tabs.forEach((element, index) => {
      element.style.left = shifts[index] ? `${shifts[index]}px` : "";
    });
  };
  /** Tab bisa bertambah atau tertutup selagi diseret; ukurannya lalu tidak cocok lagi. */
  const unchanged = () => {
    const now = tabsNow();
    return now.length === tabs.length && now.every((element, index) => element === tabs[index]);
  };

  trackDrag(event, {
    move: ({ x, y }) => {
      if (!started) {
        started = true;
        start();
      }
      const area = strip.getBoundingClientRect();
      const away = y < area.top - CANCEL_DISTANCE || y > area.bottom + CANCEL_DISTANCE;
      strip.toggleAttribute("data-sorting", true);
      tab.toggleAttribute("data-dragging", !away);
      if (away || !unchanged()) {
        insertion = from;
        place([]);
        return;
      }
      const layout = dragLayout(bounds, from, x + strip.scrollLeft - origin);
      insertion = layout.insertion;
      place(layout.shifts);
      // Bilah yang penuh ikut bergulir saat tab dibawa ke tepinya.
      tab.scrollIntoView({ block: "nearest", inline: "nearest" });
    },
    end: (point) => {
      const before = tabs.map((element) => element.getBoundingClientRect().left);
      const valid = point && unchanged();
      strip.removeAttribute("data-sorting");
      tab.removeAttribute("data-dragging");
      place([]);
      if (valid) {
        flushSync(() => drop(insertion));
      }
      if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
        return;
      }
      // Dari posisi terakhir yang terlihat ke posisi barunya.
      tabs.forEach((element, index) => {
        const distance = (before[index] ?? 0) - element.getBoundingClientRect().left;
        if (Math.abs(distance) >= 1) {
          element.animate([{ left: `${distance}px` }, { left: "0px" }], { duration: SLIDE_MS, easing: "ease-out" });
        }
      });
    },
  });
}
