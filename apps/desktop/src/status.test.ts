import { expect, test } from "vitest";
import { clockText, networkLook, nextCheckMs, OFFLINE_PERIOD_MS, ONLINE_PERIOD_MS, timeText } from "./status";

const online = (latencyMs: number) => ({ kind: "online" as const, target: "1.1.1.1:443", latencyMs });
const offline = { kind: "offline" as const, tried: "1.1.1.1:443, 8.8.8.8:443" };

test("warna mengikuti status dan latensi, seperti versi Java", () => {
  expect(networkLook(null)).toBe("checking");
  expect(networkLook(online(299))).toBe("online");
  expect(networkLook(online(300))).toBe("slow");
  expect(networkLook(offline)).toBe("offline");
});

test("offline diperiksa lebih sering supaya pulihnya cepat terlihat", () => {
  expect(nextCheckMs(online(20))).toBe(ONLINE_PERIOD_MS);
  expect(nextCheckMs(online(900))).toBe(ONLINE_PERIOD_MS);
  expect(nextCheckMs(offline)).toBe(OFFLINE_PERIOD_MS);
  expect(OFFLINE_PERIOD_MS).toBeLessThan(ONLINE_PERIOD_MS);
});

test("jam selalu memakai titik dua dan dua digit", () => {
  expect(timeText(new Date(2026, 11, 9, 7, 5, 3))).toBe("07:05:03");
});

test("tanggal memakai nama hari dan bulan sesuai bahasa", () => {
  const text = clockText(new Date(2026, 11, 9, 14, 30, 5), "id-ID");
  expect(text).toMatch(/^Rabu, 09 Des 2026 {2}14:30:05/);
  expect(clockText(new Date(2026, 11, 9, 14, 30, 5), "en-GB")).toMatch(/^Wednesday,? 09 Dec 2026 {2}14:30:05/);
});
