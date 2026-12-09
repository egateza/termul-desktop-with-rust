import { describe, expect, it } from "vitest";
import { typeAheadMatch } from "./typeAhead";

describe("typeAheadMatch", () => {
  const names = ["banyak", "src", "app.conf", "nginx.conf", "Konfig.ini", "baca.md"];

  it("awal nama lebih dulu, lalu bagian tengah", () => {
    expect(typeAheadMatch(names, "ba")).toBe(0);
    expect(typeAheadMatch(names, "bac")).toBe(5);
    expect(typeAheadMatch(names, "KON")).toBe(4);
    expect(typeAheadMatch(names, "conf")).toBe(2);
    expect(typeAheadMatch(names, "x.c")).toBe(3);
  });

  it("tidak ada yang cocok", () => {
    expect(typeAheadMatch(names, "zz")).toBe(-1);
    expect(typeAheadMatch(names, "")).toBe(-1);
  });
});
