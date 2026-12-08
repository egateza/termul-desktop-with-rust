import { useEffect, useState } from "react";
import { loadFileIcon, type Settings } from "./ipc";

/** Sama dengan batas di Rust. */
const MAX_CACHED = 512;
/** Jenis baru yang ditanyakan per folder, supaya folder dengan ribuan ekstensi tidak membanjiri IPC. */
const MAX_PER_FOLDER = 64;

/** URL `blob:` ikon per ekstensi, atau `null` kalau OS tidak memberinya. Berlaku untuk semua panel. */
const cache = new Map<string, string | null>();
const pending = new Set<string>();
const listeners = new Set<() => void>();

/** Setelah editor atau cara membuka file diganti: ikon yang tampil bisa berubah. */
export function forgetFileIcons(): void {
  for (const url of cache.values()) {
    if (url) {
      URL.revokeObjectURL(url);
    }
  }
  cache.clear();
  for (const listener of listeners) {
    listener();
  }
}

/**
 * Jenis file seperti aturan Windows: `.env` berekstensi `env`, titik dan spasi di akhir dibuang. Kosong untuk file tanpa
 * ekstensi, `null` kalau ekstensinya tidak wajar. Sama dengan `type_key` di Rust.
 */
export function iconExtension(name: string): string | null {
  const trimmed = name.replace(/[. ]+$/, "");
  const dot = trimmed.lastIndexOf(".");
  if (dot < 0) {
    return "";
  }
  const extension = trimmed.slice(dot + 1).toLowerCase();
  return /^[a-z0-9_-]{1,16}$/.test(extension) ? extension : null;
}

/** Kunci cache: ikon yang sama bisa berbeda kalau cara membukanya berbeda. */
export const iconKey = (openWith: Settings["openWith"], extension: string) => `${openWith}:${extension}`;

/** Ikon dari program yang dikaitkan OS dengan jenis file itu, seperti di Explorer. */
export function useFileIcons(names: readonly string[], openWith: Settings["openWith"]): ReadonlyMap<string, string | null> {
  const [version, setVersion] = useState(0);
  useEffect(() => {
    const changed = () => setVersion((old) => old + 1);
    listeners.add(changed);
    return () => {
      listeners.delete(changed);
    };
  }, []);
  const key = names.join("\n");
  useEffect(() => {
    const wanted = [...new Set(names.map(iconExtension))]
      .filter((extension): extension is string => extension !== null)
      .filter((extension) => !cache.has(iconKey(openWith, extension)) && !pending.has(iconKey(openWith, extension)))
      .slice(0, MAX_PER_FOLDER);
    for (const extension of wanted) {
      if (cache.size + pending.size >= MAX_CACHED) {
        break;
      }
      const cached = iconKey(openWith, extension);
      pending.add(cached);
      loadFileIcon(extension, openWith)
        .then(
          (bytes) => {
            const image = bytes.byteLength > 0 ? new Blob([bytes], { type: "image/png" }) : null;
            cache.set(cached, image && URL.createObjectURL(image));
          },
          () => cache.set(cached, null),
        )
        .finally(() => {
          pending.delete(cached);
          // Juga kalau user sudah pindah folder: ekstensi yang sama bisa ada di folder berikutnya.
          setVersion((version) => version + 1);
        });
    }
    // `key` mewakili isi `names`, yang bisa berupa array baru dengan isi yang sama. `version` berubah setelah
    // `forgetFileIcons`, dan setiap kali ada ikon yang selesai dimuat.
  }, [key, openWith, version]);
  return cache;
}
