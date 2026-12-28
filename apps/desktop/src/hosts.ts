import type { IconName } from "./icons";
import type { Host, HostChange, HostGroup, HostInput, HostList, OsInfo, SecretKind, UserProfile } from "./ipc";
import { matchesWords } from "./search";

/** Yang dipilih di kolom kiri pengelola host. `local` berisi terminal lokal, bukan host. */
export type View = { kind: "all" | "favorites" | "recent" | "local" } | { kind: "group"; name: string };

/** Isian awal host baru dan Quick connect. */
export const EMPTY_HOST: HostInput = {
  name: "",
  group: "",
  host: "",
  port: 22,
  username: "",
  protocol: "SSH",
  authMethod: "AGENT",
  privateKeyPath: null,
  jumpHostId: null,
  environment: "NONE",
  initialDirectory: null,
  notes: null,
  sensitive: null,
};

/** Secret yang berasal dari profil user kalau host memakainya; sama dengan `Vault::owner` di Rust. */
export const USER_SECRETS: readonly SecretKind[] = ["login", "sudo"];

/** Menyamakan username dengan profil user yang dipilih. Pilihan yang profilnya sudah dihapus dilepas. */
export function withUser(host: HostInput, users: readonly UserProfile[]): HostInput {
  const user = users.find(({ id }) => id === host.userId);
  return user ? { ...host, username: user.username } : { ...host, userId: null };
}

/** Kunci terminal lokal di pengaturan `disabledHosts`; host memakai id-nya sendiri. */
export const shellKey = (key: string) => `shell:${key}`;

/** Menonaktifkan atau mengaktifkan lagi `keys`, tanpa kunci ganda. */
export function withDisabled(current: readonly string[], keys: readonly string[], disabled: boolean): string[] {
  const rest = current.filter((key) => !keys.includes(key));
  return disabled ? [...rest, ...keys] : rest;
}

/** Host yang dinonaktifkan tidak ikut. Grup yang menjadi kosong karenanya juga tidak. */
export function enabledGroups(groups: HostGroup[], disabled: readonly string[]): HostGroup[] {
  if (disabled.length === 0) {
    return groups;
  }
  return groups
    .map(({ name, hosts }) => ({ name, hosts: hosts.filter(({ id }) => !disabled.includes(id)), had: hosts.length }))
    .filter(({ hosts, had }) => hosts.length > 0 || had === 0)
    .map(({ name, hosts }) => ({ name, hosts }));
}

// Map, bukan objek biasa: id dari server seperti `constructor` tidak boleh mengenai isi prototype.
const OS_ICONS: ReadonlyMap<string, IconName> = new Map(Object.entries({
  ubuntu: "os-ubuntu",
  debian: "os-debian",
  raspbian: "os-raspberry-pi",
  rhel: "os-redhat",
  centos: "os-redhat",
  fedora: "os-redhat",
  rocky: "os-redhat",
  almalinux: "os-redhat",
  ol: "os-redhat",
  amzn: "os-redhat",
  arch: "os-arch",
  manjaro: "os-arch",
  alpine: "os-alpine",
  freebsd: "os-freebsd",
  opensuse: "os-opensuse",
  "opensuse-leap": "os-opensuse",
  "opensuse-tumbleweed": "os-opensuse",
  sles: "os-opensuse",
  suse: "os-opensuse",
  // Penanda versi Java untuk host yang hanya dibuka lewat SFTP dan OS-nya tidak terbaca.
  sftp: "sftp",
} satisfies Record<string, IconName>));

/** Ikon OS host. Distro yang tidak dikenal memakai distro induknya (`ID_LIKE`), lalu ikon Linux. */
export function osIcon(os: OsInfo | undefined): IconName {
  if (!os) {
    return "host";
  }
  const ids = [os.id, ...(os.idLike ?? [])];
  return ids.map((id) => OS_ICONS.get(id)).find((icon) => icon !== undefined) ?? "os-linux";
}

/** Seperti `OsInfo::label` di Rust: nama lengkapnya, atau id dan versinya. */
export function osLabel(os: OsInfo): string {
  return os.prettyName ?? [os.id, os.versionId].filter(Boolean).join(" ");
}

export function address({ username, host, port }: Pick<HostInput, "username" | "host" | "port">): string {
  return `${username}@${host}${port === 22 ? "" : `:${port}`}`;
}

/** Semua kata harus ada di nama, alamat, username, grup, atau catatan. */
export function matches(host: Host, query: string): boolean {
  return matchesWords([host.name, address(host), host.group, host.notes ?? ""], query);
}

/** Hanya grup yang masih berisi host. */
export function searchGroups(groups: HostGroup[], query: string): HostGroup[] {
  return groups
    .map(({ name, hosts }) => ({ name, hosts: hosts.filter((host) => matches(host, query)) }))
    .filter(({ hosts }) => hosts.length > 0);
}

export function hostsIn({ groups, favorites, recent }: HostList, view: View): Host[] {
  if (view.kind === "local") {
    return [];
  }
  if (view.kind === "group") {
    return groups.find(({ name }) => name === view.name)?.hosts ?? [];
  }
  // Yang tanpa grup paling akhir.
  const ordered = [...groups.filter(({ name }) => name), ...groups.filter(({ name }) => !name)];
  const hosts = ordered.flatMap((group) => group.hosts);
  if (view.kind === "all") {
    const favorite = new Set(favorites);
    return [
      ...hosts.filter(({ id }) => favorite.has(id)),
      ...hosts.filter(({ id }) => !favorite.has(id)),
    ];
  }
  const byId = new Map(hosts.map((host) => [host.id, host]));
  const ids = view.kind === "favorites" ? favorites : recent;
  return ids.flatMap((id) => byId.get(id) ?? []);
}

/** Pilihan di daftar. `anchor` adalah awal rentang untuk Shift, `cursor` baris yang terakhir disentuh. */
export interface Selection {
  ids: string[];
  anchor: string | null;
  cursor: string | null;
}

export const NO_SELECTION: Selection = { ids: [], anchor: null, cursor: null };

export function select(
  current: Selection,
  order: string[],
  id: string,
  mode: "only" | "toggle" | "range",
): Selection {
  if (mode === "toggle") {
    const ids = current.ids.includes(id)
      ? current.ids.filter((other) => other !== id)
      : [...current.ids, id];
    return { ids, anchor: id, cursor: id };
  }
  const from = current.anchor === null ? -1 : order.indexOf(current.anchor);
  if (mode === "only" || from < 0) {
    return { ids: [id], anchor: id, cursor: id };
  }
  const to = order.indexOf(id);
  const ids = order.slice(Math.min(from, to), Math.max(from, to) + 1);
  return { ids, anchor: current.anchor, cursor: id };
}

/** `null` kalau sudah di ujung. */
export function shifted(ids: string[], id: string, step: -1 | 1): string[] | null {
  const from = ids.indexOf(id);
  const to = from + step;
  if (from < 0 || to < 0 || to >= ids.length) {
    return null;
  }
  const next = ids.filter((other) => other !== id);
  next.splice(to, 0, id);
  return next;
}

/** Grup induk dari `group`, atau "" untuk grup paling atas. */
export function groupParent(group: string): string {
  return group.slice(0, Math.max(group.lastIndexOf("/"), 0));
}

/** Nama grup tanpa induknya. */
export function groupLabel(group: string): string {
  return group.slice(group.lastIndexOf("/") + 1);
}

/** Jumlah host di `group` beserta subgrupnya, yang menjadi tanpa grup kalau grup itu dihapus. */
export function hostsWithin(groups: HostGroup[], group: string): number {
  return groups
    .filter(({ name }) => name && (name === group || name.startsWith(`${group}/`)))
    .reduce((sum, { hosts }) => sum + hosts.length, 0);
}

/** Perubahan untuk menduplikat `host` dengan id baru dan nama salinan yang belum dipakai. */
export function duplicateChange(
  host: Host,
  all: Host[],
  copyName: (name: string, number: number) => string,
): Extract<HostChange, { kind: "duplicate" }> {
  const name = freeName(all, (number) => copyName(host.name, number));
  return { kind: "duplicate", id: host.id, copy: crypto.randomUUID(), name };
}

/** Nama pertama yang belum dipakai host lain. */
export function freeName(hosts: Host[], format: (number: number) => string): string {
  const taken = new Set(hosts.map(({ name }) => name.toLowerCase()));
  let number = 1;
  while (taken.has(format(number).toLowerCase())) {
    number++;
  }
  return format(number);
}

/** Perintah OpenSSH yang setara, hanya untuk ditampilkan. */
export type Protocol = Host["protocol"];

export const PROTOCOLS: readonly Protocol[] = ["SSH", "FTPS", "FTPS_IMPLICIT", "FTP"];

const DEFAULT_PORT: Record<Protocol, number> = { SSH: 22, FTPS: 21, FTPS_IMPLICIT: 990, FTP: 21 };

/** Host yang hanya punya panel file: tanpa terminal, jump host, dan key. */
export function isFtp({ protocol }: Pick<Host, "protocol">): boolean {
  return protocol !== "SSH";
}

/** Port saat protokol diganti: bawaan protokol lama diganti bawaan yang baru, port pilihan user tidak diubah. */
export function portFor(port: number, from: Protocol, to: Protocol): number {
  return port === DEFAULT_PORT[from] ? DEFAULT_PORT[to] : port;
}

/** Cara menyambung dari luar TermUL, untuk ditampilkan dan disalin. */
export function sshCommand(host: Host, hosts: Host[]): string {
  if (isFtp(host)) {
    const scheme = host.protocol === "FTP" ? "ftp" : "ftps";
    const port = host.port === DEFAULT_PORT[host.protocol] ? "" : `:${host.port}`;
    return `${scheme}://${host.username}@${host.host}${port}`;
  }
  const byId = new Map(hosts.map((other) => [other.id, other]));
  const jumps: Host[] = [];
  let jump = host.jumpHostId ? byId.get(host.jumpHostId) : undefined;
  while (jump && !jumps.includes(jump)) {
    // OpenSSH menyebut jump host dari yang paling dekat dengan komputer ini.
    jumps.unshift(jump);
    jump = jump.jumpHostId ? byId.get(jump.jumpHostId) : undefined;
  }
  return [
    "ssh",
    ...(host.port === 22 ? [] : [`-p ${host.port}`]),
    ...(host.authMethod === "KEY" && host.privateKeyPath ? [`-i "${host.privateKeyPath}"`] : []),
    ...(jumps.length > 0 ? [`-J ${jumps.map(address).join(",")}`] : []),
    `${host.username}@${host.host}`,
  ].join(" ");
}

/** Kunci status buka/tutup grup di panel host, sama bentuknya dengan versi Java. */
export function foldKey(group: string): string {
  return `group:${group}`;
}

/** Daftar grup yang tertutup setelah `key` dibuka atau ditutup, tanpa duplikat dan terurut. */
export function toggleFold(collapsed: readonly string[], key: string): string[] {
  const next = new Set(collapsed);
  if (!next.delete(key)) {
    next.add(key);
  }
  return [...next].sort();
}

/** Host SSH yang bisa dipakai sebagai jump host, selain `except` sendiri. */
export function jumpHostsFrom(hosts: readonly Host[], except?: string): Host[] {
  return hosts.filter((other) => other.id !== except && !isFtp(other));
}
