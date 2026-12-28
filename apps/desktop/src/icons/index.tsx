import { createContext, useContext } from "react";
import flat from "./packs/termul-flat.js";
import line from "./packs/termul-line.js";
import type { IconPackData } from "./types";

export type IconPack = "line" | "flat";

const PACKS: Record<IconPack, IconPackData> = { line, flat };

export const ICON_PACKS = (Object.keys(PACKS) as IconPack[]).map((id) => ({ id, name: PACKS[id].name }));

/** Ikon yang dipakai UI. Semuanya harus ada di setiap paket; dicek di icons.test.ts. */
export const ICON_NAMES = [
  "add",
  "check",
  "chevron-down",
  "clear",
  "close",
  "connect",
  "copy",
  "delete",
  "disable",
  "display-settings",
  "download",
  "edit",
  "enable",
  "error",
  "export",
  "favorite",
  "file",
  "file-text",
  "fingerprint",
  "folder",
  "folder-add",
  "folder-open",
  "folder-up",
  "history",
  "home",
  "host",
  "host-add",
  "import",
  "info",
  "keyboard",
  "loading",
  "lock",
  "more",
  "os-alpine",
  "os-arch",
  "os-debian",
  "os-freebsd",
  "os-linux",
  "os-opensuse",
  "os-raspberry-pi",
  "os-redhat",
  "os-ubuntu",
  "open-external",
  "password",
  "permissions",
  "reconnect",
  "refresh",
  "settings",
  "show",
  "sftp",
  "sidebar",
  "snippet",
  "sort",
  "split-right",
  "success",
  "symlink",
  "tag",
  "terminal",
  "unlock",
  "upload",
  "user",
  "warning",
] as const;

export type IconName = (typeof ICON_NAMES)[number];

/** Isi SVG per nama. Warna paket flat langsung dipasang; aksen paket garis diwarnai lewat CSS (`--icon-accent`). */
export function iconBodies(pack: IconPackData): ReadonlyMap<string, string> {
  const icons = pack.groups.flatMap((group) => group.icons);
  const palette = pack.palette ?? {};
  return new Map(
    icons.map(({ name, body }) => [
      name,
      body.replace(/\{(\w+)\}/g, (unknown, color: string) => palette[color] ?? unknown),
    ]),
  );
}

const BODIES: Record<IconPack, ReadonlyMap<string, string>> = {
  line: iconBodies(line),
  flat: iconBodies(flat),
};

export const IconPackContext = createContext<IconPack>("line");

interface Props {
  name: IconName;
  size?: number;
  className?: string;
}

/** Hiasan: teks atau `aria-label` di tombolnya yang menjelaskan artinya. */
export function Icon({ name, size = 16, className }: Props) {
  const pack = useContext(IconPackContext);
  const data = PACKS[pack];
  // Di bawah ukuran grid garis dipertebal, supaya tebalnya di layar tidak ikut mengecil.
  const stroke = (data.stroke ?? 1.25) * Math.max(1, data.grid / size);
  const paint =
    data.mode === "stroke"
      ? {
          stroke: "currentColor",
          strokeWidth: Math.round(stroke * 100) / 100,
          strokeLinecap: "round" as const,
          strokeLinejoin: "round" as const,
        }
      : {};
  return (
    <svg
      className={className ? `icon ${className}` : "icon"}
      data-pack={pack}
      width={size}
      height={size}
      viewBox={`0 0 ${data.grid} ${data.grid}`}
      fill="none"
      aria-hidden="true"
      focusable="false"
      {...paint}
      // Hanya data paket yang ikut dibundel, tidak pernah teks dari server atau file user.
      dangerouslySetInnerHTML={{ __html: BODIES[pack].get(name) ?? "" }}
    />
  );
}
