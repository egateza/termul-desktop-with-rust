import { useEffect, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { useShortcut, withKey } from "./ShortcutsContext";
import {
  discardDraft,
  draftSecret,
  listSecrets,
  removeSecret,
  type SecretKind,
  storeSecret,
} from "./ipc";

interface Props {
  /** Id host atau profil user. Kosong = belum disimpan: password menunggu di Rust sampai form disimpan, dengan id `draft`. */
  id?: string;
  draft: string;
  kinds: readonly SecretKind[];
  /** Password terisi, tetapi belum disimpan. */
  onDraft?: () => void;
  onError: (reason: unknown) => void;
}

/** Password diketik di dialog native, jadi di sini hanya terlihat mana yang sudah diisi. */
export function HostSecrets({ id, draft, kinds, onDraft, onError }: Props) {
  const t = useMessages();
  const [filled, setFilled] = useState<SecretKind[]>([]);

  useEffect(() => {
    if (id) {
      listSecrets(id).then(setFilled, onError);
      return;
    }
    // Form ditutup: yang belum disimpan dibuang.
    return () => void discardDraft(draft, null);
  }, [id, draft, onError]);

  const store = async (kind: SecretKind) => {
    if (id) {
      await storeSecret(id, kind);
      setFilled(await listSecrets(id));
    } else if (await draftSecret(draft, kind)) {
      onDraft?.();
      setFilled((existing) => [...existing.filter((other) => other !== kind), kind]);
    }
  };
  const remove = async (kind: SecretKind) => {
    if (id) {
      await removeSecret(id, kind);
      setFilled(await listSecrets(id));
    } else {
      await discardDraft(draft, kind);
      setFilled((existing) => existing.filter((other) => other !== kind));
    }
  };

  const sudoKey = useShortcut("injectSudo");
  const rootKey = useShortcut("injectRoot");
  return (
    <fieldset className="secrets wide">
      <legend>{t.secrets.title}</legend>
      {kinds.map((kind) => {
        const combo = kind === "sudo" ? sudoKey : kind === "root" ? rootKey : "";
        const label = withKey(t.secrets.kinds[kind], combo);
        const exists = filled.includes(kind);
        return (
          <div key={kind} data-kind={kind}>
            <span>{label}</span>
            <span className="secret-state">
              {exists ? (id ? t.secrets.stored : t.secrets.waiting) : t.secrets.missing}
            </span>
            <button
              type="button"
              className="button store icon-only"
              aria-label={`${exists ? t.secrets.replace : t.secrets.fill} ${label}`}
              data-tip={`${exists ? t.secrets.replace : t.secrets.fill} ${label}`}
              onClick={() => {
                store(kind).catch(onError);
              }}
            >
              <Icon name="edit" />
            </button>
            {exists && (
              <button
                type="button"
                className="button remove icon-only"
                aria-label={`${t.common.delete} ${label}`}
                data-tip={`${t.common.delete} ${label}`}
                onClick={() => {
                  remove(kind).catch(onError);
                }}
              >
                <Icon name="delete" />
              </button>
            )}
          </div>
        );
      })}
    </fieldset>
  );
}
