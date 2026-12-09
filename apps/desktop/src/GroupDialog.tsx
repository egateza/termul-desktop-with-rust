import { useMessages } from "./i18n";
import type { HostChange, HostGroup } from "./ipc";
import { NameListDialog, type NameListItem } from "./NameListDialog";

interface Props {
  groups: HostGroup[];
  onChange: (change: HostChange) => Promise<unknown>;
  onRenamed: (from: string, to: string) => void;
  onClose: () => void;
}

function parent(group: string): string {
  return group.slice(0, Math.max(group.lastIndexOf("/"), 0));
}

function label(group: string): string {
  return group.slice(group.lastIndexOf("/") + 1);
}

export function GroupDialog({ groups, onChange, onRenamed, onClose }: Props) {
  const t = useMessages();
  const named = groups.filter(({ name }) => name);
  const hostsWithin = (group: string) =>
    named
      .filter(({ name }) => name === group || name.startsWith(`${group}/`))
      .reduce((sum, { hosts }) => sum + hosts.length, 0);

  const items = named.map(({ name, hosts }): NameListItem => {
    const siblings = named.filter((other) => parent(other.name) === parent(name));
    const index = siblings.findIndex((other) => other.name === name);
    return {
      key: name,
      label: label(name),
      detail: t.groups.hosts(hosts.length),
      depth: name.split("/").length - 1,
      canMoveUp: index > 0,
      canMoveDown: index < siblings.length - 1,
      deleteBody: t.groups.confirmDelete(name, hostsWithin(name)),
    };
  });

  return (
    <NameListDialog
      texts={{ ...t.groups, add: t.groups.newGroup }}
      items={items}
      addHint={`${t.groups.newGroup}, ${t.form.groupHint}`}
      onAdd={(group) => onChange({ kind: "addGroup", group })}
      onRename={(group, name) =>
        onChange({ kind: "renameGroup", group, name }).then(() =>
          onRenamed(group, parent(group) ? `${parent(group)}/${name}` : name),
        )
      }
      onMove={(group, up) => onChange({ kind: "shiftGroup", group, up })}
      onDelete={(group) => onChange({ kind: "deleteGroup", group })}
      onClose={onClose}
    />
  );
}
