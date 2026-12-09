import { expect, test } from "vitest";
import { GRACE_MS, SensitiveLock } from "./sensitiveLock";

// Mengikuti SensitiveLockTest versi Java.

const T0 = 1_000_000;

function locked() {
  const lock = new SensitiveLock();
  lock.left(T0 - 10_000);
  expect(lock.returned(T0, true, true)).toBe(true);
  return lock;
}

test("kembali setelah pindah konteks mengunci host sensitif", () => {
  const lock = new SensitiveLock();
  lock.left(T0);
  expect(lock.returned(T0 + GRACE_MS, true, true)).toBe(true);
  expect(lock.locked).toBe(true);
});

test("pergi sebentar atau host tidak sensitif tidak mengunci", () => {
  const lock = new SensitiveLock();
  lock.left(T0);
  expect(lock.returned(T0 + GRACE_MS - 1, true, true)).toBe(false);

  lock.left(T0);
  expect(lock.returned(T0 + 60_000, false, true)).toBe(false);
});

test("fokus lepas tanpa pindah tab atau aplikasi tidak mengunci", () => {
  const lock = new SensitiveLock();
  lock.left(T0); // misalnya dialog native aplikasi ini
  expect(lock.returned(T0 + 60_000, true, false)).toBe(false);
  expect(lock.locked).toBe(false);
});

test("fokus pertama kali tanpa pergi tidak mengunci", () => {
  expect(new SensitiveLock().returned(T0, true, true)).toBe(false); // tab baru dibuka: pilihan sadar user
});

test("waktu pergi dihitung dari fokus lepas pertama", () => {
  const lock = new SensitiveLock();
  lock.left(T0);
  lock.left(T0 + 1000);
  expect(lock.returned(T0 + GRACE_MS, true, true)).toBe(true);
});

test("host diedit menjadi tidak sensitif membuka kunci saat kembali", () => {
  expect(locked().returned(T0, false, true)).toBe(false);
});

test("Enter membuka kunci, tombol lain ditelan", () => {
  const lock = locked();
  expect(lock.onKey("L", false)).toBe("swallow");
  expect(lock.onKey("Ctrl+C", false)).toBe("swallow");
  expect(lock.onKey("Ctrl+V", false)).toBe("swallow");
  expect(lock.onKey("Shift+Enter", false)).toBe("swallow");
  expect(lock.locked).toBe(true);

  expect(lock.onKey("Enter", false)).toBe("unlock");
  expect(lock.locked).toBe(false);
  expect(lock.onKey("L", false)).toBe("pass");
});

test("Enter di numpad juga membuka kunci", () => {
  expect(locked().onKey("NumpadEnter", false)).toBe("unlock");
});

test("shortcut aplikasi dan pindah tab tetap jalan saat terkunci", () => {
  const lock = locked();
  expect(lock.onKey("Ctrl+Shift+W", true)).toBe("pass");
  expect(lock.onKey("Ctrl+Tab", false)).toBe("pass");
  expect(lock.onKey("Ctrl+Shift+Tab", false)).toBe("pass");
  expect(lock.onKey("Alt+F4", true)).toBe("pass");
  expect(lock.onKey("Tab", false)).toBe("swallow"); // completion shell
  expect(lock.locked).toBe(true);
});

test("tidak terkunci, semua tombol diteruskan", () => {
  expect(new SensitiveLock().onKey("Enter", false)).toBe("pass");
});
