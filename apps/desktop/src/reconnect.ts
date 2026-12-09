/**
 * Sambung ulang sendiri saat koneksi putus, bertahap seperti `Reconnector` versi Java: percobaan pertama langsung,
 * kalau gagal menunggu 15 detik lalu mencoba lagi, kalau gagal lagi menunggu 30 detik lalu mencoba lagi, dan kalau
 * tetap gagal berhenti. Sesudah itu user menyambung ulang sendiri.
 */
export const RETRY_DELAYS_S = [15, 30];

/**
 * Jeda dalam detik sebelum percobaan ke-`attempt` (mulai 1), atau `null` kalau tidak ada percobaan itu lagi.
 * Percobaan pertama tanpa jeda.
 */
export function delayBefore(attempt: number): number | null {
  if (attempt <= 1) {
    return 0;
  }
  return RETRY_DELAYS_S[attempt - 2] ?? null;
}
