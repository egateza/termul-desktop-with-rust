import { expect, test } from "vitest";
import { imageType } from "./terminalImage";

const bytes = (...values: (number | string)[]) =>
  new Uint8Array(values.flatMap((value) => (typeof value === "string" ? [...value].map((c) => c.charCodeAt(0)) : [value])));

test("jenis gambar dikenali dari isinya, sama dengan Rust", () => {
  expect(imageType(bytes(0x89, "PNG", 0x0d, 0x0a))).toBe("image/png");
  expect(imageType(bytes(0xff, 0xd8, 0xff, 0xe0))).toBe("image/jpeg");
  expect(imageType(bytes("GIF89a"))).toBe("image/gif");
  expect(imageType(bytes("RIFF", 0, 0, 0, 0, "WEBP"))).toBe("image/webp");
  expect(imageType(bytes("BM"))).toBe("image/bmp");
  expect(imageType(bytes("<svg"))).toBeNull();
  expect(imageType(new Uint8Array())).toBeNull();
});
