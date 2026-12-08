import { useState } from "react";
import type { Host, HostGroup } from "./ipc";

interface Props {
  groups: HostGroup[];
  onConnect: (host: Host) => void;
  onEdit: (host: Host | null) => void;
  onImport: () => void;
  onSettings: () => void;
}

/** Semua kata harus ada di nama, alamat, username, grup, atau catatan. */
function search(groups: HostGroup[], query: string): HostGroup[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return groups
    .map(({ name, hosts }) => ({
      name,
      hosts: hosts.filter((host) => {
        const text = [host.name, host.host, host.username, name, host.notes ?? ""]
          .join("\n")
          .toLowerCase();
        return words.every((word) => text.includes(word));
      }),
    }))
    .filter(({ hosts }) => hosts.length > 0);
}

export function HostPanel({ groups, onConnect, onEdit, onImport, onSettings }: Props) {
  const [query, setQuery] = useState("");
  const found = search(groups, query);
  const first = found[0]?.hosts[0];

  return (
    <aside className="hosts">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (query && first) {
            onConnect(first);
            setQuery("");
          }
        }}
      >
        <input
          className="field"
          type="search"
          placeholder="Cari host"
          aria-label="Cari host"
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <button type="button" className="button primary" onClick={() => onEdit(null)}>
          Tambah
        </button>
      </form>

      <div className="host-list">
        {found.map(({ name, hosts }) => (
          <section key={name}>
            {name && <h2>{name.replaceAll("/", " / ")}</h2>}
            <ul>
              {hosts.map((host) => (
                <li key={host.id}>
                  <button
                    type="button"
                    className="host"
                    title={host.notes ?? undefined}
                    onClick={() => onConnect(host)}
                  >
                    <span className="environment" data-environment={host.environment} />
                    <span className="host-name">{host.name}</span>
                    <span className="host-address">
                      {host.username}@{host.host}
                    </span>
                  </button>
                  <button
                    type="button"
                    className="host-edit"
                    aria-label={`Edit ${host.name}`}
                    onClick={() => onEdit(host)}
                  >
                    Edit
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ))}
        {found.length === 0 && (
          <p>{groups.length > 0 ? "Tidak ada host yang cocok." : "Belum ada host."}</p>
        )}
      </div>

      <div className="hosts-actions">
        <button type="button" className="button" onClick={onImport}>
          Impor dari Java
        </button>
        <button type="button" className="button" id="settings" onClick={onSettings}>
          Tampilan
        </button>
      </div>
    </aside>
  );
}
