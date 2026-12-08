import { expect, it } from "vitest";
import type { KnownHost } from "./ipc";
import { matchesKnownHost } from "./knownHosts";

const entry: KnownHost = {
  line: "[db.example]:2222 ssh-ed25519 AAAA",
  hosts: "[db.example]:2222",
  marker: null,
  algorithm: "ssh-ed25519",
  fingerprint: "SHA256:AbC123",
};

it("mencari di host, tipe key, dan fingerprint", () => {
  for (const query of ["", "DB.example", "ed25519 2222", "sha256:abc"]) {
    expect(matchesKnownHost(entry, query), query).toBe(true);
  }
  expect(matchesKnownHost(entry, "db rsa")).toBe(false);
  // Isi key mentah tidak ikut dicari.
  expect(matchesKnownHost(entry, "AAAA")).toBe(false);
});

it("nama yang di-hash tetap bisa dicari lewat fingerprint atau penandanya", () => {
  const hashed = { ...entry, hosts: null, marker: "@revoked" };
  expect(matchesKnownHost(hashed, "revoked abc123")).toBe(true);
  expect(matchesKnownHost(hashed, "db")).toBe(false);
});
