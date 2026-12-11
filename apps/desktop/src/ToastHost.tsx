import { type ReactNode, useEffect, useLayoutEffect, useState } from "react";
import { createPortal } from "react-dom";

/**
 * Satu wadah untuk semua notifikasi, selalu di depan dan di tempat yang sama: pojok kanan bawah area kerja (terminal
 * dan panel file).
 *
 * Dialog modal membuat semua yang di luarnya tidak bisa diklik, termasuk popover. Jadi wadahnya dipindah ke dalam
 * dialog yang paling atas selama ada dialog terbuka, lalu kembali ke `body`. Isinya dirender lewat portal, sehingga
 * pindah tempat tidak membuat notifikasi dibuat ulang dan timer-nya tidak mulai dari awal.
 */
export function ToastHost({ children }: { children: ReactNode }) {
  const [host] = useState(() => {
    const element = document.createElement("div");
    element.className = "toasts";
    return element;
  });

  // Dialog dibuka berurutan: yang terakhir dibuka yang paling atas.
  useLayoutEffect(() => {
    let opened: HTMLDialogElement[] = [];
    const place = () => {
      const open = Array.from(document.querySelectorAll("dialog")).filter((dialog) => dialog.open);
      opened = [...opened.filter((dialog) => open.includes(dialog)), ...open.filter((dialog) => !opened.includes(dialog))];
      const target = opened[opened.length - 1] ?? document.body;
      if (host.parentElement !== target) {
        target.append(host);
      }
    };
    place();
    const observer = new MutationObserver(place);
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["open"] });
    return () => {
      observer.disconnect();
      host.remove();
    };
  }, [host]);

  // Sejajar dengan area kerja, yaitu terminal bersama panel file. Bukan area terminal saja: di tab yang hanya berisi
  // panel file, area terminal tidak tampil dan lebarnya 0, sehingga notifikasinya ikut tidak terlihat.
  useEffect(() => {
    const area = document.querySelector(".panes");
    if (!area) {
      return;
    }
    const align = () => {
      const box = area.getBoundingClientRect();
      host.style.setProperty("--area-right", `${window.innerWidth - box.right}px`);
      host.style.setProperty("--area-bottom", `${window.innerHeight - box.bottom}px`);
      host.style.setProperty("--area-width", `${box.width}px`);
    };
    align();
    const observer = new ResizeObserver(align);
    observer.observe(area);
    window.addEventListener("resize", align);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", align);
    };
  }, [host]);

  return createPortal(children, host);
}
