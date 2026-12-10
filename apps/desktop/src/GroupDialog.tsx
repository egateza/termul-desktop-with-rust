import { groupLabel as label, groupParent as parent, hostsWithin } from "./hosts";
import { useMessages } from "./i18n";
import type { HostChange, HostGroup } from "./ipc";
import { NameListDialog, type NameListItem } from "./NameListDialog";

interface Props {
  groups: HostGroup[];
  onChange: (change: HostChange) => Promise<unknown>;
  onRenamed: (from: string, to: string) => void;
  onClose: () => void;
}

export function GroupDialog({ groups, onChange, onRenamed, onClose }: Props) {
  const t = useMessages();
  const named = groups.filter(({ name }) => name);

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
      deleteBody: t.groups.confirmDelete(name, hostsWithin(groups, name)),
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
