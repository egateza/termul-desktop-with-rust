import type { NetworkStatus } from "./ipc";

/**
 * Jadwal dan tampilan status internet di panel bawah, seperti versi Java: diperiksa tiap 15 detik saat online, dan
 * lebih sering saat offline supaya pulihnya cepat terlihat. Latensi mulai 300 ms dianggap lambat.
 */
export const ONLINE_PERIOD_MS = 15_000;
export const OFFLINE_PERIOD_MS = 3_000;
export const SLOW_MS = 300;

/** `null` = belum pernah diperiksa. */
export type NetworkLook = "checking" | "online" | "slow" | "offline";

export function networkLook(status: NetworkStatus | null): NetworkLook {
  if (!status) {
    return "checking";
  }
  if (status.kind === "offline") {
    return "offline";
  }
  return status.latencyMs >= SLOW_MS ? "slow" : "online";
}

/** Jeda sampai pemeriksaan berikutnya. */
export function nextCheckMs(status: NetworkStatus): number {
  return status.kind === "online" ? ONLINE_PERIOD_MS : OFFLINE_PERIOD_MS;
}

const pad = (value: number) => String(value).padStart(2, "0");

/** Jam `HH:mm:ss`, selalu dengan titik dua seperti versi Java (id-ID memakai titik). */
export function timeText(date: Date): string {
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

/** Tanggal dan jam di panel bawah, seperti versi Java: `Rabu, 09 Des 2026  14:30:05 WIB`. */
export function clockText(date: Date, locale: string): string {
  const day = new Intl.DateTimeFormat(locale, { weekday: "long", day: "2-digit", month: "short", year: "numeric" });
  const zone = new Intl.DateTimeFormat(locale, { timeZoneName: "short" })
    .formatToParts(date)
    .find((part) => part.type === "timeZoneName")?.value;
  return [`${day.format(date)}  ${timeText(date)}`, zone].filter(Boolean).join(" ");
}
