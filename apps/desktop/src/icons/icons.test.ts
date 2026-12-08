import { expect, test } from "vitest";
import { ICON_NAMES, iconBodies } from ".";
import flat from "./packs/termul-flat.js";
import line from "./packs/termul-line.js";

test.each([line, flat])("paket $name punya semua ikon yang dipakai UI", (pack) => {
  const bodies = iconBodies(pack);
  for (const name of ICON_NAMES) {
    expect(bodies.get(name), name).toMatch(/^<(path|rect|circle|line|polyline|polygon|ellipse)\b/);
  }
});

test("warna paket flat terisi semua", () => {
  for (const body of iconBodies(flat).values()) {
    expect(body).not.toContain("{");
  }
});

test("paket garis tidak menulis warna sendiri, supaya ikut warna teks dan tema", () => {
  for (const body of iconBodies(line).values()) {
    expect(body).not.toMatch(/(fill|stroke)="[^"]/);
    expect(body).not.toMatch(/<(script|foreignObject)|on\w+=|href/i);
  }
});
