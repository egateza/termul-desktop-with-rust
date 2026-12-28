import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { useShortcut, withKey } from "./ShortcutsContext";

interface Props {
  kind: "sudo" | "root";
  onInject: () => void;
}

/** Tombol mengambang saat server meminta password sudo atau root. Sama dengan menekan hotkey-nya. */
export function InjectButton({ kind, onInject }: Props) {
  const t = useMessages();
  const combo = useShortcut(kind === "sudo" ? "injectSudo" : "injectRoot");
  return (
    <button
      type="button"
      className="button primary inject-button"
      data-tip={withKey(t.terminal.injectTip, combo)}
      // Fokus tetap di terminal, supaya user bisa langsung mengetik.
      onMouseDown={(event) => event.preventDefault()}
      onClick={onInject}
    >
      <Icon name="password" />
      {t.terminal.injectLabel[kind]}
    </button>
  );
}
