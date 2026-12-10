import { useEffect, useState } from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { FileFieldDialog } from "./FileFieldDialog";
import type { FormTarget } from "./HostManager";
import type { PanelTarget } from "./HostPanel";
import { duplicateChange, groupLabel, hostsIn, hostsWithin, isFtp, shellKey } from "./hosts";
import { useMessages } from "./i18n";
import { forgetFtpsCertificate, type Host, type HostChange, type HostList, type ShellChoice } from "./ipc";
import { Menu, type MenuItem } from "./Menu";

interface Props {
  target: PanelTarget;
  at: { x: number; y: number };
  list: HostList;
  disabled: readonly string[];
  onConnect: (host: Host) => void;
  /** Tab panel file saja, tanpa terminal. */
  onOpenFiles: (host: Host) => void;
  onOpenShell: (shell: ShellChoice) => void;
  /** Membuka Kelola host dengan form host itu, atau host baru di grup tertentu. */
  onForm: (target: FormTarget) => void;
  onChange: (change: HostChange) => Promise<HostList>;
  onDelete: (ids: string[]) => Promise<void>;
  onDisabled: (keys: string[], disabled: boolean) => void;
  onNotify: (text: string) => void;
  onError: (reason: unknown) => void;
  /** Dipanggil setelah menu, dan dialog lanjutannya kalau ada, selesai. */
  onClose: () => void;
}

/** Dialog lanjutan dari menu: konfirmasi hapus atau ganti nama grup. */
type Follow = { kind: "deleteHost"; host: Host } | { kind: "deleteGroup"; name: string } | { kind: "renameGroup"; name: string };

/** Menu klik kanan panel host, seperti versi Java: isinya tergantung yang diklik. */
export function HostPanelMenu(props: Props) {
  const { target, list, onError, onNotify } = props;
  const t = useMessages();
  const [menuOpen, setMenuOpen] = useState(true);
  const [follow, setFollow] = useState<Follow | null>(null);

  // Menu memanggil onClose sebelum aksinya; komponen ini baru selesai kalau aksinya tidak membuka dialog lanjutan.
  const { onClose } = props;
  useEffect(() => {
    if (!menuOpen && !follow) {
      onClose();
    }
  }, [menuOpen, follow, onClose]);

  const toggleDisabled = (key: string): MenuItem => {
    const off = props.disabled.includes(key);
    return {
      icon: off ? "enable" : "disable",
      label: off ? t.manager.enable : t.manager.disable,
      run: () => props.onDisabled([key], !off),
    };
  };

  const forgetCertificate = (host: Host) =>
    forgetFtpsCertificate(host.id).then((forgotten) => forgotten && onNotify(t.ftps.forgotten), onError);

  const items = (): { label: string; groups: MenuItem[][] } => {
    switch (target.kind) {
      case "host": {
        const { host } = target;
        const starred = list.favorites.includes(host.id);
        return {
          label: t.panel.menu(host.name),
          groups: [
            isFtp(host)
              ? [
                  { icon: "sftp", label: t.panel.openFiles, run: () => props.onConnect(host) },
                  ...(host.protocol === "FTP"
                    ? []
                    : [
                        {
                          icon: "fingerprint" as const,
                          label: t.ftps.forget,
                          run: () => forgetCertificate(host),
                        },
                      ]),
                ]
              : [
                  { icon: "terminal", label: t.panel.openTerminal, run: () => props.onConnect(host) },
                  { icon: "sftp", label: t.panel.openFilesOnly, run: () => props.onOpenFiles(host) },
                ],
            [
              { icon: "edit", label: t.common.edit, run: () => props.onForm({ host, group: "" }) },
              {
                icon: "copy",
                label: t.manager.duplicate,
                run: () => {
                  const request = duplicateChange(host, hostsIn(list, { kind: "all" }), t.manager.copyName);
                  props.onChange(request).then((next) => {
                    onNotify(t.manager.duplicated);
                    const created = hostsIn(next, { kind: "all" }).find(({ id }) => id === request.copy);
                    if (created) {
                      props.onForm({ host: created, group: "" });
                    }
                  }, onError);
                },
              },
              {
                icon: "favorite",
                label: starred ? t.manager.removeFavorite : t.manager.addFavorite,
                run: () => {
                  props.onChange({ kind: "setFavorite", id: host.id, favorite: !starred }).catch(onError);
                },
              },
              toggleDisabled(host.id),
            ],
            [{ icon: "delete", label: t.common.delete, danger: true, run: () => setFollow({ kind: "deleteHost", host }) }],
          ],
        };
      }
      case "group": {
        const { name } = target;
        return {
          label: t.panel.menu(name),
          groups: [
            [{ icon: "host-add", label: t.panel.newHostInGroup, run: () => props.onForm({ host: null, group: name }) }],
            [
              { icon: "edit", label: t.groups.renameShort, run: () => setFollow({ kind: "renameGroup", name }) },
              {
                icon: "delete",
                label: t.panel.deleteGroup,
                danger: true,
                run: () => setFollow({ kind: "deleteGroup", name }),
              },
            ],
          ],
        };
      }
      case "shell": {
        const { shell } = target;
        return {
          label: t.panel.menu(shell.name),
          groups: [
            [{ icon: "terminal", label: t.panel.openTerminal, run: () => props.onOpenShell(shell) }],
            [toggleDisabled(shellKey(shell.key))],
          ],
        };
      }
      case "empty":
        return {
          label: t.panel.listMenu,
          groups: [[{ icon: "host-add", label: t.manager.newHost, run: () => props.onForm({ host: null, group: "" }) }]],
        };
    }
  };

  const done = () => setFollow(null);
  const { label, groups } = items();
  return (
    <>
      {menuOpen && <Menu label={label} at={props.at} groups={groups} onClose={() => setMenuOpen(false)} />}
      {follow?.kind === "deleteHost" && (
        <ConfirmDialog
          title={t.manager.deleteTitle([follow.host.name])}
          body={t.manager.deleteBody}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            done();
            if (accepted) {
              props.onDelete([follow.host.id]).then(() => onNotify(t.manager.deleted(1)), onError);
            }
          }}
        />
      )}
      {follow?.kind === "deleteGroup" && (
        <ConfirmDialog
          title={t.groups.remove(follow.name)}
          body={t.groups.confirmDelete(follow.name, hostsWithin(list.groups, follow.name))}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            done();
            if (accepted) {
              props.onChange({ kind: "deleteGroup", group: follow.name }).catch(onError);
            }
          }}
        />
      )}
      {follow?.kind === "renameGroup" && (
        <FileFieldDialog
          title={t.groups.rename(follow.name)}
          label={t.groups.name}
          accept={t.groups.renameShort}
          initial={groupLabel(follow.name)}
          valid={(value) => value.trim() !== ""}
          onSubmit={(value) => props.onChange({ kind: "renameGroup", group: follow.name, name: value.trim() })}
          onClose={done}
        />
      )}
    </>
  );
}
