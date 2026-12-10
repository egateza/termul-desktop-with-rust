import { useEffect, useRef } from "react";
import { type Particle, remaining, spawn, step } from "./trailParticles";

/**
 * Jejak partikel yang mengikuti kursor di atas elemen induknya. Canvas-nya transparan, jadi latarnya tetap milik tema,
 * dan warna partikelnya diambil dari `--accent` dan `--foreground`. Animasi hanya berjalan selama masih ada partikel,
 * dan tidak ada sama sekali kalau sistem meminta gerakan dikurangi.
 */
export function CursorTrail() {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const element = canvas.current;
    const host = element?.parentElement;
    const context = element?.getContext("2d");
    if (!element || !host || !context || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      return;
    }
    let particles: Particle[] = [];
    let frame = 0;
    let last = 0;
    let previous: { x: number; y: number } | null = null;
    let colors = { accent: "", foreground: "" };

    const resize = () => {
      const ratio = devicePixelRatio || 1;
      element.width = Math.round(element.clientWidth * ratio);
      element.height = Math.round(element.clientHeight * ratio);
    };
    const observer = new ResizeObserver(resize);
    observer.observe(element);

    const draw = (now: number) => {
      // Jeda panjang (tab browser disembunyikan, window diminimalkan) tidak membuat partikel melompat jauh.
      const ms = last ? Math.min(now - last, 50) : 16;
      last = now;
      particles = step(particles, ms);
      const ratio = element.width / Math.max(element.clientWidth, 1);
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      context.clearRect(0, 0, element.clientWidth, element.clientHeight);
      for (const particle of particles) {
        const left = remaining(particle);
        const color = particle.accent ? colors.accent : colors.foreground;
        context.globalAlpha = left * 0.85;
        context.fillStyle = color;
        context.shadowColor = color;
        context.shadowBlur = 8;
        context.beginPath();
        context.arc(particle.x, particle.y, particle.size * (0.4 + 0.6 * left), 0, Math.PI * 2);
        context.fill();
      }
      if (particles.length > 0) {
        frame = requestAnimationFrame(draw);
      } else {
        frame = 0;
        last = 0;
      }
    };

    const move = (event: PointerEvent) => {
      const box = element.getBoundingClientRect();
      const x = event.clientX - box.left;
      const y = event.clientY - box.top;
      const distance = previous ? Math.hypot(x - previous.x, y - previous.y) : 0;
      previous = { x, y };
      particles = spawn(particles, x, y, distance);
      if (!frame) {
        // Dibaca setiap animasi dimulai, supaya ganti tema langsung terlihat.
        const style = getComputedStyle(element);
        colors = {
          accent: style.getPropertyValue("--accent").trim(),
          foreground: style.getPropertyValue("--foreground").trim(),
        };
        frame = requestAnimationFrame(draw);
      }
    };
    const leave = () => {
      previous = null;
    };
    host.addEventListener("pointermove", move);
    host.addEventListener("pointerleave", leave);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      host.removeEventListener("pointermove", move);
      host.removeEventListener("pointerleave", leave);
    };
  }, []);

  return <canvas ref={canvas} className="cursor-trail" aria-hidden="true" />;
}
