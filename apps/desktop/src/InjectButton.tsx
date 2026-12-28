import { type MouseEvent, useEffect, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { InjectChoice, InjectKind, PromptKind } from "./ipc";
import { Menu, type MenuItem } from "./Menu";
import { useShortcut, withKey } from "./ShortcutsContext";

interface Props {
  prompt: PromptKind;
  choices?: (prompt: PromptKind) => Promise<InjectChoice[]>;
  /** Tanpa `user` berarti password milik host tab ini. */
  onInject: (kind: InjectKind, user?: string) => void;
  onError: (reason: unknown) => void;
  /** Menu pilihannya ditutup, jadi fokus kembali ke terminal. */
  onClose: () => void;
}

/** Fokus tetap di terminal, supaya user bisa langsung mengetik. */
const keepFocus = (event: MouseEvent) => event.preventDefault();

/**
 * Tombol mengambang saat server meminta password sudo atau root. Klik sama dengan menekan hotkey-nya; panah di sebelahnya
 * memilih password lain. Kalau host-nya belum punya password itu, klik langsung membuka pilihannya.
 */
export function InjectButton({ prompt, choices, onInject, onError, onClose }: Props) {
  const t = useMessages();
  const combo = useShortcut(prompt === "sudo" ? "injectSudo" : "injectRoot");
  const box = useRef<HTMLDivElement>(null);
  const [saved, setSaved] = useState<InjectChoice[]>([]);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const latest = useRef({ choices, onError });
  useEffect(() => {
    latest.current = { choices, onError };
  });

  useEffect(() => {
    let gone = false;
    latest.current
      .choices?.(prompt)
      .then((found) => !gone && setSaved(found))
      .catch((reason: unknown) => !gone && latest.current.onError(reason));
    return () => {
      gone = true;
    };
  }, [prompt]);

  const isDefault = ({ kind, user }: InjectChoice) => kind === prompt && !user;
  const others = saved.some((choice) => !isDefault(choice));
  const pick = () => {
    const area = box.current?.getBoundingClientRect();
    if (area) {
      setAt({ x: area.left, y: area.bottom });
    }
  };
  const item = ({ kind, user }: InjectChoice): MenuItem => ({
    icon: user ? "user" : "password",
    label: user ? `${user.name} (${user.username}) · ${t.secrets.kinds[kind]}` : t.secrets.kinds[kind],
    run: () => onInject(kind, user?.id),
  });

  return (
    <div ref={box} className="inject-button">
      <button
        type="button"
        className="button primary"
        data-tip={withKey(t.terminal.injectTip, combo)}
        onMouseDown={keepFocus}
        onClick={() => (others && !saved.some(isDefault) ? pick() : onInject(prompt))}
      >
        <Icon name="password" />
        {t.terminal.injectLabel[prompt]}
      </button>
      {others && (
        <button
          type="button"
          className="button primary"
          aria-label={t.terminal.injectPick}
          aria-haspopup="menu"
          aria-expanded={!!at}
          data-tip={t.terminal.injectPick}
          onMouseDown={keepFocus}
          onClick={pick}
        >
          <Icon name="chevron-down" />
        </button>
      )}
      {at && (
        <Menu
          label={t.terminal.injectPick}
          at={at}
          titles={[t.terminal.injectHost, t.terminal.injectUsers]}
          groups={[saved.filter(({ user }) => !user).map(item), saved.filter(({ user }) => user).map(item)]}
          onClose={() => {
            setAt(null);
            onClose();
          }}
        />
      )}
    </div>
  );
}
