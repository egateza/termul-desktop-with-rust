import { useEffect, useRef } from "react";
import { placeTooltip } from "./tooltipPlace";

/** Jeda sebelum tooltip pertama muncul, dalam ms. */
const SHOW_DELAY = 300;
/** Setelah tooltip hilang, tooltip berikutnya dalam rentang ini muncul tanpa jeda. */
const WARM_FOR = 600;

/**
 * Tooltip untuk semua elemen ber-atribut `data-tip`. Dipakai sebagai ganti `title`, yang jedanya di WebView2 lama
 * dan tidak bisa diatur, sehingga sering tidak muncul kalau mouse lewat sebentar.
 *
 * Ditaruh sekali di App. Memakai popover supaya tampil di atas dialog modal juga. Teksnya diisi lewat
 * `textContent`, jadi tidak pernah dirender sebagai HTML.
 */
export function TooltipLayer() {
  const tipRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const tip = tipRef.current;
    if (!tip) return;
    let current: HTMLElement | null = null;
    let timer: number | undefined;
    let hiddenAt = 0;

    const show = (target: HTMLElement) => {
      const text = target.dataset.tip;
      if (!text || !target.isConnected) return;
      tip.textContent = text;
      if (!tip.matches(":popover-open")) tip.showPopover();
      const box = target.getBoundingClientRect();
      const size = tip.getBoundingClientRect();
      const place = placeTooltip(box, size, { width: window.innerWidth, height: window.innerHeight });
      tip.style.left = `${place.left}px`;
      tip.style.top = `${place.top}px`;
      // Kalau sama dengan label tombolnya, tidak perlu dibacakan dua kali oleh screen reader.
      if (target.getAttribute("aria-label") !== text) target.setAttribute("aria-describedby", tip.id);
    };

    const hide = () => {
      window.clearTimeout(timer);
      if (current) current.removeAttribute("aria-describedby");
      current = null;
      if (tip.matches(":popover-open")) {
        tip.hidePopover();
        hiddenAt = performance.now();
      }
    };

    const enter = (target: HTMLElement | null) => {
      if (target === current) return;
      const warm = tip.matches(":popover-open") || performance.now() - hiddenAt < WARM_FOR;
      hide();
      if (!target) return;
      current = target;
      if (warm) show(target);
      else timer = window.setTimeout(() => show(target), SHOW_DELAY);
    };

    const tipTarget = (node: EventTarget | null) =>
      node instanceof Element ? node.closest<HTMLElement>("[data-tip]") : null;

    const onOver = (event: PointerEvent) => enter(tipTarget(event.target));
    const onOut = (event: PointerEvent) => {
      if (!event.relatedTarget) enter(null);
    };
    const onFocus = (event: FocusEvent) => {
      const target = tipTarget(event.target);
      if (target?.matches(":focus-visible")) enter(target);
    };
    const onBlur = () => {
      if (current && !current.matches(":hover")) hide();
    };

    document.addEventListener("pointerover", onOver);
    document.addEventListener("pointerout", onOut);
    document.addEventListener("focusin", onFocus);
    document.addEventListener("focusout", onBlur);
    // Diklik, mengetik, atau bergulir: tooltip mengganggu, jadi disembunyikan.
    document.addEventListener("pointerdown", hide, true);
    document.addEventListener("keydown", hide, true);
    document.addEventListener("wheel", hide, { capture: true, passive: true });
    window.addEventListener("blur", hide);
    return () => {
      hide();
      document.removeEventListener("pointerover", onOver);
      document.removeEventListener("pointerout", onOut);
      document.removeEventListener("focusin", onFocus);
      document.removeEventListener("focusout", onBlur);
      document.removeEventListener("pointerdown", hide, true);
      document.removeEventListener("keydown", hide, true);
      document.removeEventListener("wheel", hide, { capture: true });
      window.removeEventListener("blur", hide);
    };
  }, []);

  return <div ref={tipRef} id="tooltip" className="tooltip" role="tooltip" popover="manual" />;
}
