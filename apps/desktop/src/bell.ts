import { terminalBell } from "./ipc";

/**
 * Reaksi saat server mengirim bell (BEL), seperti versi Java: bunyi sistem dan/atau window bergetar. Keduanya bisa
 * dimatikan di Pengaturan > Terminal.
 */

export const SHAKE_STEPS = 26;
export const SHAKE_AMPLITUDE = 14;
const STEP_MS = 16;
/** Satu siklus kiri-kanan = 6 langkah (~100 ms); lebih cepat dari itu terlihat sebagai kedip, bukan getar. */
const STEPS_PER_CYCLE = 6;
/**
 * Bell dari output server bisa datang ribuan kali per detik, jadi bunyinya tidak diminta lebih sering dari ini supaya
 * IPC tidak kebanjiran. Rust tetap membatasi sendiri (`BellLimit`), karena itulah yang dipercaya.
 */
const SOUND_GAP_MS = 150;

/** Geseran horizontal (px) pada langkah ke-`step`: sinus yang meredam, 0 di awal dan di langkah terakhir. */
export function shakeOffset(step: number): number {
  if (step <= 0 || step >= SHAKE_STEPS) {
    return 0;
  }
  const decay = 1 - step / SHAKE_STEPS;
  return Math.round(Math.sin((2 * Math.PI * step) / STEPS_PER_CYCLE) * SHAKE_AMPLITUDE * decay);
}

let shaking: Animation | null = null;
let lastSound = -Infinity;

/**
 * Menggetarkan isi window. Yang digeser elemen `.app`, bukan window-nya, jadi tetap bekerja saat maximized. Bell yang
 * datang selagi masih bergetar memulai getarannya dari awal, jadi setiap bell terlihat.
 */
function shake(): void {
  if (shaking?.playState === "running") {
    shaking.currentTime = 0;
    return;
  }
  const target = document.querySelector<HTMLElement>(".app");
  if (!target) {
    return;
  }
  const keyframes = Array.from({ length: SHAKE_STEPS + 1 }, (_, step) => ({
    translate: `${shakeOffset(step)}px 0`,
  }));
  shaking = target.animate(keyframes, { duration: SHAKE_STEPS * STEP_MS, easing: "linear" });
}

export function ringBell(settings: { bellSound: boolean; bellShake: boolean }, onError: (reason: unknown) => void) {
  if (settings.bellSound) {
    const now = performance.now();
    if (now - lastSound >= SOUND_GAP_MS) {
      lastSound = now;
      terminalBell().catch(onError);
    }
  }
  if (settings.bellShake) {
    shake();
  }
}
