/** Pesan aplikasi yang tampil sebagai notifikasi. */
export interface Notice {
  id: number;
  text: string;
  failed: boolean;
  /** Tidak hilang sendiri. */
  keep: boolean;
}

const MAX_NOTICES = 4;

/** Pesan yang sama tidak ditumpuk, hanya waktunya yang diulang. Kalau penuh, yang paling lama dibuang. */
export function addNotice(notices: Notice[], notice: Notice): Notice[] {
  const others = notices.filter(
    ({ text, failed }) => text !== notice.text || failed !== notice.failed,
  );
  return [...others, notice].slice(-MAX_NOTICES);
}
