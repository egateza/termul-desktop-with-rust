import type { KnownHost } from "./ipc";

/** Semua kata harus ada di nama host, tipe key, penanda, atau fingerprint. */
export function matchesKnownHost({ hosts, marker, algorithm, fingerprint }: KnownHost, query: string): boolean {
  const text = [hosts ?? "", marker ?? "", algorithm, fingerprint].join("\n").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word));
}
