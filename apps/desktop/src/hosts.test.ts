import { describe, expect, it } from "vitest";
import {
  duplicateChange,
  enabledGroups,
  foldKey,
  freeName,
  groupLabel,
  groupParent,
  hostsIn,
  hostsWithin,
  matches,
  osIcon,
  osLabel,
  NO_SELECTION,
  searchGroups,
  select,
  shifted,
  address,
  EMPTY_HOST,
  isFtp,
  jumpHostsFrom,
  portFor,
  sshCommand,
  toggleFold,
  withDisabled,
  withUser,
} from "./hosts";
import type { Host, HostList } from "./ipc";

function host(id: string, change: Partial<Host> = {}): Host {
  return {
    id,
    name: id,
    group: "",
    host: `${id}.contoh`,
    port: 22,
    username: "dev",
    protocol: "SSH",
    authMethod: "AGENT",
    privateKeyPath: null,
    jumpHostId: null,
    environment: "NONE",
    initialDirectory: null,
    notes: null,
    sensitive: null,
    guarded: false,
    ...change,
  };
}

const ids = (hosts: Host[]) => hosts.map(({ id }) => id);

const LIST: HostList = {
  groups: [
    { name: "", hosts: [host("lepas")] },
    { name: "Kosong", hosts: [] },
    { name: "Produksi", hosts: [host("db", { group: "Produksi" }), host("web", { group: "Produksi" })] },
  ],
  favorites: ["web", "sudah-dihapus"],
  recent: ["lepas", "db"],
  users: [],
};

it("username mengikuti profil user yang dipilih", () => {
  const users = [{ id: "u1", name: "Deploy", username: "deploy" }];
  expect(withUser(host("web", { userId: "u1" }), users)).toMatchObject({ userId: "u1", username: "deploy" });
  // Profilnya dihapus selagi form terbuka.
  expect(withUser(host("web", { userId: "hilang" }), users)).toMatchObject({ userId: null, username: "dev" });
});

describe("daftar host", () => {
  it("mendahulukan favorit dan menaruh yang tanpa grup paling akhir", () => {
    expect(ids(hostsIn(LIST, { kind: "all" }))).toEqual(["web", "db", "lepas"]);
  });

  it("memakai urutannya sendiri untuk favorit, terakhir dipakai, dan grup", () => {
    expect(ids(hostsIn(LIST, { kind: "favorites" }))).toEqual(["web"]);
    expect(ids(hostsIn(LIST, { kind: "recent" }))).toEqual(["lepas", "db"]);
    expect(ids(hostsIn(LIST, { kind: "group", name: "Produksi" }))).toEqual(["db", "web"]);
    expect(hostsIn(LIST, { kind: "group", name: "Tidak ada" })).toEqual([]);
  });

  it("mencari semua kata di nama, alamat, grup, dan catatan", () => {
    const target = host("api", { group: "Produksi", port: 2211, notes: "Server Pembayaran" });
    expect(matches(target, " PEMBAYARAN produksi ")).toBe(true);
    expect(matches(target, "dev@api.contoh:2211")).toBe(true);
    expect(matches(target, "api staging")).toBe(false);
    expect(matches(target, "")).toBe(true);
  });

  it("menyembunyikan grup tanpa host", () => {
    expect(searchGroups(LIST.groups, "").map(({ name }) => name)).toEqual(["", "Produksi"]);
    expect(searchGroups(LIST.groups, "web").map(({ name }) => name)).toEqual(["Produksi"]);
  });

  it("tidak menampilkan host nonaktif, juga grup yang menjadi kosong karenanya", () => {
    const shown = enabledGroups(LIST.groups, ["lepas", "db"]);
    expect(shown.map(({ name, hosts }) => [name, ids(hosts)])).toEqual([
      ["Kosong", []],
      ["Produksi", ["web"]],
    ]);
    expect(enabledGroups(LIST.groups, [])).toBe(LIST.groups);
    expect(hostsIn(LIST, { kind: "local" })).toEqual([]);
  });

  it("memecah nama grup bertingkat dan menghitung host di dalamnya beserta subgrupnya", () => {
    expect(groupParent("A/B/C")).toBe("A/B");
    expect(groupParent("A")).toBe("");
    expect(groupLabel("A/B/C")).toBe("C");
    const groups = [
      { name: "", hosts: [host("lepas")] },
      { name: "A", hosts: [host("a1")] },
      { name: "A/B", hosts: [host("b1"), host("b2")] },
      { name: "AB", hosts: [host("lain")] },
    ];
    expect(hostsWithin(groups, "A")).toBe(3);
    expect(hostsWithin(groups, "A/B")).toBe(2);
  });

  it("menduplikat dengan id baru dan nama salinan yang belum dipakai", () => {
    const all = [host("web"), host("web (salinan)", { id: "x" })];
    const copyName = (name: string, number: number) => (number === 1 ? `${name} (salinan)` : `${name} (salinan ${number})`);
    const request = duplicateChange(host("web"), all, copyName);
    expect(request).toMatchObject({ kind: "duplicate", id: "web", name: "web (salinan 2)" });
    expect(request.copy).not.toBe("web");
  });

  it("menonaktifkan dan mengaktifkan lagi tanpa kunci ganda", () => {
    expect(withDisabled(["a"], ["a", "shell:cmd"], true)).toEqual(["a", "shell:cmd"]);
    expect(withDisabled(["a", "shell:cmd"], ["a"], false)).toEqual(["shell:cmd"]);
    expect(withDisabled([], ["b"], false)).toEqual([]);
  });
});

describe("quick connect", () => {
  it("jump host hanya host SSH, tanpa host itu sendiri", () => {
    const hosts = [host("a"), host("b"), host("ftp", { protocol: "FTPS" })];
    expect(jumpHostsFrom(hosts, "a").map(({ id }) => id)).toEqual(["b"]);
    expect(jumpHostsFrom(hosts).map(({ id }) => id)).toEqual(["a", "b"]);
  });

  it("nama profil sementara diambil dari alamatnya", () => {
    expect(address({ ...EMPTY_HOST, username: "deploy", host: "contoh.test" })).toBe("deploy@contoh.test");
    expect(address({ ...EMPTY_HOST, username: "u", host: "h", port: 2222 })).toBe("u@h:2222");
  });
});

describe("pilihan", () => {
  const order = ["a", "b", "c", "d"];

  it("klik memilih satu, Ctrl menambah dan mengurangi", () => {
    const one = select(NO_SELECTION, order, "b", "only");
    const two = select(one, order, "d", "toggle");
    expect(two.ids).toEqual(["b", "d"]);
    expect(select(two, order, "b", "toggle").ids).toEqual(["d"]);
    expect(select(two, order, "a", "only").ids).toEqual(["a"]);
  });

  it("Shift memilih rentang dari titik awal yang sama, ke dua arah", () => {
    const start = select(NO_SELECTION, order, "b", "only");
    const down = select(start, order, "d", "range");
    expect(down.ids).toEqual(["b", "c", "d"]);
    expect(select(down, order, "a", "range").ids).toEqual(["a", "b"]);
  });

  it("Shift tanpa titik awal yang tampil memilih satu", () => {
    expect(select(NO_SELECTION, order, "c", "range").ids).toEqual(["c"]);
    const hidden = { ids: ["x"], anchor: "x", cursor: "x" };
    expect(select(hidden, order, "c", "range").ids).toEqual(["c"]);
  });
});

describe("urutan", () => {
  it("bergeser satu langkah dan berhenti di ujung", () => {
    expect(shifted(["a", "b", "c"], "b", -1)).toEqual(["b", "a", "c"]);
    expect(shifted(["a", "b", "c"], "b", 1)).toEqual(["a", "c", "b"]);
    expect(shifted(["a", "b"], "a", -1)).toBeNull();
    expect(shifted(["a", "b"], "b", 1)).toBeNull();
    expect(shifted(["a", "b"], "x", 1)).toBeNull();
  });
});

it("nama salinan tidak bentrok", () => {
  const format = (number: number) => `Web (${number})`;
  const taken = [host("1", { name: "web (1)" }), host("2", { name: "Web (2)" })];
  expect(freeName([], format)).toBe("Web (1)");
  expect(freeName(taken, format)).toBe("Web (3)");
});

describe("perintah ssh", () => {
  it("menyebut port, key, dan jump host dari yang terdekat", () => {
    const luar = host("luar", { port: 2222 });
    const dalam = host("dalam", { jumpHostId: "luar" });
    const db = host("db", {
      port: 2211,
      authMethod: "KEY",
      privateKeyPath: "~/.ssh/kunci kerja",
      jumpHostId: "dalam",
    });
    expect(sshCommand(luar, [])).toBe("ssh -p 2222 dev@luar.contoh");
    expect(sshCommand(db, [luar, dalam, db])).toBe(
      'ssh -p 2211 -i "~/.ssh/kunci kerja" -J dev@luar.contoh:2222,dev@dalam.contoh dev@db.contoh',
    );
  });

  it("host FTP ditulis sebagai alamat ftp", () => {
    expect(sshCommand(host("web", { protocol: "FTPS", port: 21 }), [])).toBe("ftps://dev@web.contoh");
    expect(sshCommand(host("lama", { protocol: "FTP", port: 2121 }), [])).toBe("ftp://dev@lama.contoh:2121");
    expect(sshCommand(host("arsip", { protocol: "FTPS_IMPLICIT", port: 990 }), [])).toBe("ftps://dev@arsip.contoh");
  });

  it("port bawaan ikut protokol, port pilihan user tetap", () => {
    expect(portFor(22, "SSH", "FTPS")).toBe(21);
    expect(portFor(21, "FTPS", "FTPS_IMPLICIT")).toBe(990);
    expect(portFor(2222, "SSH", "FTP")).toBe(2222);
    expect(isFtp({ protocol: "FTP" })).toBe(true);
    expect(isFtp({ protocol: "SSH" })).toBe(false);
  });

  it("berhenti kalau jump host berputar", () => {
    const a = host("a", { jumpHostId: "b" });
    const b = host("b", { jumpHostId: "a" });
    expect(sshCommand(a, [a, b])).toContain("-J ");
  });
});

it("grup yang ditutup tersimpan tanpa duplikat dan terurut", () => {
  const closed = toggleFold(toggleFold([], foldKey("Produksi")), foldKey("Dev"));
  expect(closed).toEqual(["group:Dev", "group:Produksi"]);
  expect(toggleFold(closed, foldKey("Produksi"))).toEqual(["group:Dev"]);
});

describe("OS host", () => {
  it("memakai ikon distro, lalu distro induknya, lalu ikon Linux", () => {
    expect(osIcon(undefined)).toBe("host");
    expect(osIcon({ id: "ubuntu" })).toBe("os-ubuntu");
    expect(osIcon({ id: "rocky", idLike: ["rhel", "centos", "fedora"] })).toBe("os-redhat");
    expect(osIcon({ id: "linuxmint", idLike: ["ubuntu", "debian"] })).toBe("os-ubuntu");
    expect(osIcon({ id: "gentoo" })).toBe("os-linux");
    // Id dari server tidak boleh mengenai isi prototype objek.
    expect(osIcon({ id: "constructor", idLike: ["__proto__"] })).toBe("os-linux");
  });

  it("label seperti versi Java", () => {
    expect(osLabel({ id: "ubuntu", versionId: "22.04", prettyName: "Ubuntu 22.04.4 LTS" })).toBe("Ubuntu 22.04.4 LTS");
    expect(osLabel({ id: "alpine", versionId: "3.20.3" })).toBe("alpine 3.20.3");
    expect(osLabel({ id: "arch" })).toBe("arch");
  });
});
