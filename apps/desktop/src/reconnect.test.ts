import { expect, test } from "vitest";
import { delayBefore } from "./reconnect";

// Mengikuti ReconnectorTest versi Java.

test("percobaan pertama langsung", () => {
  expect(delayBefore(1)).toBe(0);
});

test("menunggu 15 detik, mencoba lagi, lalu menunggu 30 detik", () => {
  expect(delayBefore(2)).toBe(15);
  expect(delayBefore(3)).toBe(30);
});

test("berhenti setelah percobaan ketiga gagal", () => {
  expect(delayBefore(4)).toBeNull();
});
