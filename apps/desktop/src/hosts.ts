import type { Host, HostChange, HostGroup, HostList } from "./ipc";
import { matchesWords } from "./search";

/** Yang dipilih di kolom kiri pengelola host. `local` berisi terminal lokal, bukan host. */
export type View = { kind: "all" | "favorites" | "recent" | "local" } | { kind: "group"; name: string };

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

export function address({ username, host, port }: Host): string {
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
export function sshCommand(host: Host, hosts: Host[]): string {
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
