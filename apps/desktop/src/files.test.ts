import { describe, expect, it } from "vitest";
import { iconExtension } from "./fileIcons";
import {
  shortPath,
  baseName,
  childPath,
  crumbs,
  localCrumbs,
  localPath,
  copyablePaths,
  applyBits,
  commonBits,
  fileColumns,
  fittingColumns,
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

describe("iconExtension", () => {
  it("hanya ekstensi sederhana yang ditanyakan ke Windows", () => {
    expect(iconExtension("Laporan.XLSX")).toBe("xlsx");
    expect(iconExtension("arsip.tar.gz")).toBe("gz");
    // Seperti Windows: nama berawalan titik adalah ekstensinya.
    expect(iconExtension(".env")).toBe("env");
    expect(iconExtension(".bash_history")).toBe("bash_history");
    expect(iconExtension("Makefile")).toBe("");
    expect(iconExtension("a.")).toBe("");
    for (const name of ["a.b c", "a.‮txt", `a.${"x".repeat(17)}`]) {
      expect(iconExtension(name)).toBeNull();
    }
  });
});

describe("izin dengan centang", () => {
  it("bit yang berbeda di antara file tidak ikut diubah", () => {
    const bits = commonBits([0o644, 0o755]);
    expect(bits.get(0o400)).toBe(true);
    expect(bits.get(0o100)).toBeNull();
    expect(bits.get(0o2)).toBe(false);
    // Hanya grup boleh menulis yang diubah user.
    const changed = new Map(bits).set(0o20, true);
    expect(applyBits(0o644, changed)).toBe(0o664);
    expect(applyBits(0o755, changed)).toBe(0o775);
  });

  it("mode yang tidak diketahui butuh semua bit dipilih", () => {
    const bits = commonBits([null]);
    expect([...bits.values()].every((value) => value === null)).toBe(true);
    expect(applyBits(null, bits)).toBeNull();
    const all = new Map([...bits.keys()].map((bit) => [bit, bit === 0o400 || bit === 0o200]));
    expect(applyBits(null, all)).toBe(0o600);
  });
});

describe("fileColumns", () => {
  it("urutannya tetap dan nama asing dibuang", () => {
    expect(fileColumns(["group", "x", "size", "size"])).toEqual(["size", "group"]);
    expect(fileColumns([])).toEqual([]);
  });
});

describe("fittingColumns", () => {
  it("kolom paling kanan disembunyikan lebih dulu saat panel sempit", () => {
    const all = fileColumns(["size", "modified", "mode", "owner", "group"]);
    expect(fittingColumns(all, 2000, 14)).toEqual(all);
    expect(fittingColumns(all, 420, 14)).toEqual(["size", "modified"]);
    expect(fittingColumns(all, 100, 14)).toEqual([]);
  });
});

describe("crumbs", () => {
  it("setiap bagian membuka path sampai bagian itu", () => {
    expect(crumbs("/etc/nginx/sites")).toEqual([
      { name: "/", path: "/" },
      { name: "etc", path: "/etc" },
      { name: "nginx", path: "/etc/nginx" },
      { name: "sites", path: "/etc/nginx/sites" },
    ]);
    expect(crumbs("/")).toEqual([{ name: "/", path: "/" }]);
    expect(crumbs("/a b/c")[2]).toEqual({ name: "c", path: "/a b/c" });
  });
});

describe("path di PC", () => {
  it("breadcrumb dari drive dan share jaringan", () => {
    expect(localCrumbs("C:\\Users\\ega")).toEqual([
      { name: "C:", path: "C:\\" },
      { name: "Users", path: "C:\\Users" },
      { name: "ega", path: "C:\\Users\\ega" },
    ]);
    expect(localCrumbs("D:\\")).toEqual([{ name: "D:", path: "D:\\" }]);
    expect(localCrumbs("\\\\srv\\data\\a")).toEqual([
      { name: "\\\\srv\\data", path: "\\\\srv\\data\\" },
      { name: "a", path: "\\\\srv\\data\\a" },
    ]);
  });

  it("path yang diketik", () => {
    expect(localPath("C:\\Users", "ega")).toBe("C:\\Users\\ega");
    expect(localPath("C:\\", "Windows")).toBe("C:\\Windows");
    expect(localPath("C:\\Users", "D:")).toBe("D:\\");
    expect(localPath("C:\\Users", "E:\\data")).toBe("E:\\data");
    expect(localPath("C:\\Users", " ")).toBe("C:\\Users");
  });
});

describe("shortPath", () => {
  it("memotong path panjang di depan", () => {
    expect(shortPath("/home/hamid")).toBe("/home/hamid");
    const long = "/var/www/html/aplikasi-rekonsiliasi/storage/logs/2026/10";
    const short = shortPath(long);
    expect([...short]).toHaveLength(40);
    expect(short.startsWith("…")).toBe(true);
    expect(short.endsWith("logs/2026/10")).toBe(true);
  });
});
