import { useEffect, useState } from "react";
import { loadTerminalImage, type Settings } from "./ipc";

/** Jenis gambar dari byte awalnya, sama dengan pemeriksaan di Rust. */
export function imageType(bytes: Uint8Array): string | null {
  const starts = (...expected: number[]) => expected.every((value, index) => bytes[index] === value);
  const webp = starts(0x52, 0x49, 0x46, 0x46) && String.fromCharCode(...bytes.slice(8, 12)) === "WEBP";
  const types: [boolean, string][] = [
    [starts(0x89, 0x50, 0x4e, 0x47), "image/png"],
    [starts(0xff, 0xd8, 0xff), "image/jpeg"],
    [starts(0x47, 0x49, 0x46, 0x38), "image/gif"],
    [starts(0x42, 0x4d), "image/bmp"],
    [webp, "image/webp"],
  ];
  return types.find(([matches]) => matches)?.[1] ?? null;
}

/**
 * URL `blob:` untuk gambar latar terminal, atau `null` kalau tanpa gambar. Dimuat ulang saat pengaturan yang sudah
 * tersimpan berubah, karena Rust membaca lokasinya dari config.
 */
export function useTerminalImage(saved: Settings, report: (reason: unknown) => void): string | null {
  const [url, setUrl] = useState<string | null>(null);
  const { terminalImage: kind, terminalImagePath: path } = saved;

  useEffect(() => {
    if (kind === "none" || (kind === "file" && !path)) {
      setUrl(null);
      return;
    }
    let cancelled = false;
    loadTerminalImage().then(
      (buffer) => {
        const bytes = new Uint8Array(buffer);
        const type = imageType(bytes);
        if (!cancelled) {
          setUrl(type ? URL.createObjectURL(new Blob([bytes], { type })) : null);
        }
      },
      (reason: unknown) => {
        // Gambar sebelumnya tidak dipakai lagi: yang dipilih sekarang adalah file yang gagal ini.
        if (!cancelled) {
          setUrl(null);
          report(reason);
        }
      },
    );
    return () => {
      cancelled = true;
    };
  }, [kind, path, report]);

  // URL lama dilepas setelah penggantinya tampil, supaya gambar tidak berkedip.
  useEffect(
    () => () => {
      if (url) {
        URL.revokeObjectURL(url);
      }
    },
    [url],
  );

  return url;
}
