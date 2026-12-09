/**
 * Kunci terminal host sensitif, seperti `SensitiveLock` versi Java: setiap kali terminal dipakai lagi setelah user
 * sempat pindah ke tab lain atau aplikasi lain, input ditahan sampai user menekan Enter. Ini mencegah perintah yang
 * dimaksudkan untuk server lain terketik di server produksi karena salah tab. Kembali dalam {@link GRACE_MS} (misalnya
 * klik singkat di tempat lain) tidak mengunci, begitu juga fokus yang hanya mampir ke sidebar atau dialog aplikasi ini.
 *
 * Logika murni; waktu diberikan pemanggil.
 */

/** Pergi sesingkat ini dianggap tidak pindah konteks. */
export const GRACE_MS = 1500;

/**
 * Perlakuan untuk satu tombol yang ditekan selama terkunci: `pass` diteruskan (tidak terkunci, atau shortcut
 * aplikasi), `swallow` ditelan supaya tidak sampai ke server, `unlock` = Enter membuka kunci dan Enter-nya ditelan.
 */
export type LockKey = "pass" | "swallow" | "unlock";

export class SensitiveLock {
  /** Kapan terminal ditinggalkan; `null` = tidak sedang ditinggalkan. */
  private leftAt: number | null = null;
  private lockedNow = false;

  get locked(): boolean {
    return this.lockedNow;
  }

  /** Terminal ditinggalkan (tab lain, aplikasi lain, atau dialog). Yang dihitung adalah saat pertama ditinggalkan. */
  left(now: number): void {
    this.leftAt ??= now;
  }

  /**
   * Terminal dipakai lagi. `sensitive` dibaca saat itu, karena host bisa sudah diedit. `contextChanged` = selama
   * pergi, user sempat memegang tab lain atau aplikasi lain. Mengembalikan `true` kalau terminal (sekarang) terkunci.
   */
  returned(now: number, sensitive: boolean, contextChanged: boolean): boolean {
    const away = contextChanged && this.leftAt !== null && now - this.leftAt >= GRACE_MS;
    this.leftAt = null;
    if (!sensitive) {
      this.lockedNow = false;
    } else if (away) {
      this.lockedNow = true;
    }
    return this.lockedNow;
  }

  unlock(): void {
    this.lockedNow = false;
  }

  /** `combo` dari `comboOf`. `appShortcut` = shortcut aplikasi (pindah atau tutup tab, dll.) yang tetap boleh jalan. */
  onKey(combo: string | null, appShortcut: boolean): LockKey {
    if (!this.lockedNow) {
      return "pass";
    }
    if (combo === "Enter" || combo === "NumpadEnter") {
      this.lockedNow = false;
      return "unlock";
    }
    if (appShortcut || combo === "Ctrl+Tab" || combo === "Ctrl+Shift+Tab") {
      return "pass";
    }
    return "swallow";
  }
}
