import { useEffect, useRef } from "react";
import { dotAt, follow, gridPoints, type Lens, NO_LENS } from "./dotLens";

/**
 * Latar grid titik untuk elemen induknya. Titik di sekitar kursor membesar, menyala dengan warna aksen, dan terdorong
 * keluar seperti di bawah kaca pembesar yang mengikuti kursor. Canvas-nya transparan, jadi latarnya tetap milik tema;
 * warnanya dari `--foreground` dan `--accent`. Animasi hanya berjalan selama lensa masih bergerak, dan kalau sistem
 * meminta gerakan dikurangi, gridnya diam tanpa lensa.
 */
export function DotGrid() {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const element = canvas.current;
    const host = element?.parentElement;
    const context = element?.getContext("2d");
    if (!element || !host || !context) {
      return;
    }
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let points: { x: number; y: number }[] = [];
    let lens: Lens = NO_LENS;
    let pointer: { x: number; y: number } | null = null;
    let frame = 0;
    let last = 0;

    const draw = () => {
      const style = getComputedStyle(element);
      const foreground = style.getPropertyValue("--foreground").trim();
      const accent = style.getPropertyValue("--accent").trim();
      const ratio = element.width / Math.max(element.clientWidth, 1);
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      context.clearRect(0, 0, element.clientWidth, element.clientHeight);
      for (const point of points) {
        const dot = dotAt(point.x, point.y, lens);
        const size = 1 + dot.lift * 2.2;
        context.globalAlpha = 0.16 + dot.lift * 0.3;
        context.fillStyle = foreground;
        context.beginPath();
        context.arc(dot.x, dot.y, size, 0, Math.PI * 2);
        context.fill();
        if (dot.lift > 0.02) {
          context.globalAlpha = dot.lift * 0.9;
          context.fillStyle = accent;
          context.fill();
        }
      }
    };

    const tick = (now: number) => {
      // Jeda panjang (window diminimalkan) tidak membuat lensa melompat.
      const ms = last ? Math.min(now - last, 50) : 16;
      last = now;
      const next = follow(lens, pointer, ms);
      lens = next.lens;
      draw();
      if (next.settled) {
        frame = 0;
        last = 0;
      } else {
        frame = requestAnimationFrame(tick);
      }
    };
    const animate = () => {
      if (!frame) {
        frame = requestAnimationFrame(tick);
      }
    };

    const resize = () => {
      const ratio = devicePixelRatio || 1;
      element.width = Math.round(element.clientWidth * ratio);
      element.height = Math.round(element.clientHeight * ratio);
      points = gridPoints(element.clientWidth, element.clientHeight);
      draw();
    };
    const observer = new ResizeObserver(resize);
    observer.observe(element);
    // Tema dipasang sebagai variabel CSS di <html>; gambar ulang supaya warnanya langsung ikut.
    const themeWatch = new MutationObserver(draw);
    themeWatch.observe(document.documentElement, { attributes: true });

    const move = (event: PointerEvent) => {
      const box = element.getBoundingClientRect();
      const at = { x: event.clientX - box.left, y: event.clientY - box.top };
      if (!pointer && lens.strength === 0) {
        // Lensa muncul di tempat kursor masuk, bukan meluncur dari posisi terakhirnya.
        lens = { ...at, strength: 0 };
      }
      pointer = at;
      animate();
    };
    const leave = () => {
      pointer = null;
      animate();
    };
    if (!still) {
      host.addEventListener("pointermove", move);
      host.addEventListener("pointerleave", leave);
    }
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      themeWatch.disconnect();
      host.removeEventListener("pointermove", move);
      host.removeEventListener("pointerleave", leave);
    };
  }, []);

  return <canvas ref={canvas} className="dot-grid" aria-hidden="true" />;
}
