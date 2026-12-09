import type { KnownHost } from "./ipc";
import { matchesWords } from "./search";

/** Semua kata harus ada di nama host, tipe key, penanda, atau fingerprint. */
export function matchesKnownHost({ hosts, marker, algorithm, fingerprint }: KnownHost, query: string): boolean {
  return matchesWords([hosts ?? "", marker ?? "", algorithm, fingerprint], query);
}
