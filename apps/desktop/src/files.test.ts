import { describe, expect, it } from "vitest";
import {
  baseName,
  childPath,
  copyablePaths,
  formatMode,
  formatSize,
  isNewName,
  nameFilter,
  parentPath,
  parseMode,
  printable,
  sortEntries,
  stemLength,
  typedPath,
} from "./files";
import type { RemoteEntry } from "./ipc";

function entry(name: string, size = 0, kind: RemoteEntry["kind"] = "file"): RemoteEntry {
  return { name, kind, link: false, size, modified: size, mode: 0o644, owner: "dev", group: "dev" };
}

it("path di server", () => {
  expect(childPath("/", "etc")).toBe("/etc");
  expect(childPath("/etc", "ssh")).toBe("/etc/ssh");
  expect(parentPath("/etc/ssh")).toBe("/etc");
  expect(parentPath("/etc")).toBe("/");
  expect(parentPath("/")).toBe("/");
  expect(baseName("/etc/ssh")).toBe("ssh");
  expect(baseName("/")).toBe("/");
});

it("nama dan izin baru", () => {
  expect(["a", ".env", "a:b", " "].every(isNewName)).toBe(true);
  expect(["", ".", "..", "a/b", "a\nb"].some(isNewName)).toBe(false);
  expect(["a.txt", "a.tar.gz", ".env", "tanpa"].map(stemLength)).toEqual([1, 5, 4, 5]);
  expect(["644", " 0755 ", "2750"].map(parseMode)).toEqual([0o644, 0o755, 0o2750]);
  expect(["", "64", "888", "rwx", "07777", "0x1", "-644"].map(parseMode)).toEqual(Array(7).fill(null));
});

it("path yang bisa menjalankan command saat ditempel tidak disalin", () => {
  expect(copyablePaths(["/srv/a b", "/srv/c"])).toBe("/srv/a b\n/srv/c");
  expect(copyablePaths(["/srv/a", "/srv/x\nreboot\n"])).toBeNull();
});

it("path yang diketik bisa relatif dari folder yang tampil", () => {
  expect(typedPath("/srv", " /etc ")).toBe("/etc");
  expect(typedPath("/srv", "~/app")).toBe("~/app");
  expect(typedPath("/srv", "app/log")).toBe("/srv/app/log");
  expect(typedPath("/srv", "..")).toBe("/srv/..");
  expect(typedPath("/srv", "  ")).toBe("/srv");
});

it("nama dari server tidak bisa mengacaukan tampilan", () => {
  expect(printable("a\nb\u202etxt.exe")).toBe("a\ufffdb\ufffdtxt.exe");
  expect(printable("laporan é 日本.txt")).toBe("laporan é 日本.txt");
});

it("ukuran dan izin", () => {
  const sizes = [0, 1023, 1024, 1536, 500 * 1024 ** 2, 1024 ** 2 - 1, 5 * 1024 ** 4];
  expect(sizes.map((size) => formatSize(size, "en-US"))).toEqual([
    "0 B",
    "1023 B",
    "1 KB",
    "1.5 KB",
    "500 MB",
    "1 MB",
    "5 TB",
  ]);
  expect(formatSize(1536, "id-ID")).toBe("1,5 KB");
  expect([0o644, 0o755, 0o4755, 0o1777, 0o2640, 0].map(formatMode)).toEqual([
    "rw-r--r--",
    "rwxr-xr-x",
    "rwsr-xr-x",
    "rwxrwxrwt",
    "rw-r-S---",
    "---------",
  ]);
});

describe("filter nama", () => {
  it("mencari sebagian nama tanpa beda huruf", () => {
    expect(nameFilter("")("apa saja")).toBe(true);
    expect(nameFilter(" Nginx ")("old-NGINX.conf")).toBe(true);
    expect(nameFilter("nginx")("apache2.conf")).toBe(false);
  });

  it("wildcard cocok dengan seluruh nama", () => {
    expect(nameFilter("*.CONF")("nginx.conf")).toBe(true);
    expect(nameFilter("*.conf")("nginx.conf.bak")).toBe(false);
    expect(nameFilter("log?.txt")("log1.txt")).toBe(true);
    expect(nameFilter("log?.txt")("log12.txt")).toBe(false);
  });

  it("karakter regex adalah teks biasa", () => {
    expect(nameFilter("a+b(1)*")("a+b(1).txt")).toBe(true);
    expect(nameFilter("a+b(1)*")("aab1.txt")).toBe(false);
    expect(nameFilter("[a]-{b}\\^$|*")("[a]-{b}\\^$|c")).toBe(true);
  });
});

it("folder selalu di atas", () => {
  const entries = [entry("f10", 1), entry("f2", 900), entry("b", 1, "directory"), entry("a", 5, "directory")];
  const names = (key: "name" | "size", descending: boolean) =>
    sortEntries(entries, { key, descending }).map(({ name }) => name);
  expect(names("name", false)).toEqual(["a", "b", "f2", "f10"]);
  expect(names("name", true)).toEqual(["b", "a", "f10", "f2"]);
  expect(names("size", false)).toEqual(["a", "b", "f10", "f2"]);
  expect(names("size", true)).toEqual(["a", "b", "f2", "f10"]);
});
