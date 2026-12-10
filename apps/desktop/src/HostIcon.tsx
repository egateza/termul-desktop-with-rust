import { osIcon } from "./hosts";
import { type IconName, Icon } from "./icons";
import type { Host } from "./ipc";

/** Ikon OS host, dengan titik environment di sudutnya. `icon` menggantikan ikon OS, misalnya untuk tab SFTP saja. */
export function HostIcon({ host, icon }: { host: Host; icon?: IconName }) {
  return (
    <span className="host-icon">
      <Icon name={icon ?? osIcon(host.os)} size={20} />
      <span className="environment" data-environment={host.environment} />
    </span>
  );
}
