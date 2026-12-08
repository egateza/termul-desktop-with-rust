import { useCallback, useEffect, useState } from "react";
import { checkUpdate, getAppInfo, type Release } from "./ipc";

/** Sama dengan versi Java: tidak bersaing dengan startup dan koneksi pertama. */
const FIRST_DELAY = 20_000;
const INTERVAL = 12 * 60 * 60 * 1000;

export interface Updates {
  /** Versi yang berjalan. */
  version: string;
  /** Pertama kali dibuka setelah versinya naik, dan pemberitahuannya belum ditutup. */
  updated: boolean;
  dismissUpdated: () => void;
  /** Rilis yang lebih baru, terbaru di depan. `null` = belum berhasil diperiksa. */
  releases: Release[] | null;
  checking: boolean;
  /** Kegagalan pemeriksaan terakhir yang diminta user. */
  problem: string | null;
  check: () => void;
}

/** Pemeriksaan otomatis yang gagal, misalnya saat offline, cukup masuk log. */
export function useUpdates(auto: boolean, report: (reason: unknown) => void): Updates {
  const [version, setVersion] = useState("");
  const [updated, setUpdated] = useState(false);
  const [releases, setReleases] = useState<Release[] | null>(null);
  const [checking, setChecking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    getAppInfo().then((info) => {
      setVersion(info.version);
      setUpdated(info.updated);
    }, report);
  }, [report]);

  useEffect(() => {
    if (!auto) {
      return;
    }
    const quietly = () => {
      checkUpdate().then(
        (found) => {
          setReleases(found);
          setProblem(null);
        },
        () => undefined,
      );
    };
    const first = window.setTimeout(quietly, FIRST_DELAY);
    const repeat = window.setInterval(quietly, INTERVAL);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(repeat);
    };
  }, [auto]);

  const check = useCallback(() => {
    setChecking(true);
    setProblem(null);
    checkUpdate()
      .then(setReleases, (reason: unknown) => setProblem(String(reason)))
      .finally(() => setChecking(false));
  }, []);
  const dismissUpdated = useCallback(() => setUpdated(false), []);

  return { version, updated, dismissUpdated, releases, checking, problem, check };
}
