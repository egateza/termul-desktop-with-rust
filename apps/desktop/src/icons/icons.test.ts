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

// Beberapa ikon di paket garis sengaja berwarna tetap, misalnya "strike". Yang dipakai UI harus ikut warna teks dan tema.
test("ikon garis yang dipakai UI tidak menulis warna sendiri", () => {
  const bodies = iconBodies(line);
  for (const name of ICON_NAMES) {
    expect(bodies.get(name), name).not.toMatch(/(fill|stroke)="[^"]/);
  }
});

// Isinya dipasang lewat innerHTML.
test.each([line, flat])("paket $name hanya berisi bentuk SVG", (pack) => {
  for (const [name, body] of iconBodies(pack)) {
    expect(body, name).not.toMatch(/<(script|foreignObject|image|use|style)|on\w+=|href|url\(/i);
  }
});
