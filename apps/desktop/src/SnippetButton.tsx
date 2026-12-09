import { type PointerEvent, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { SnippetCorner } from "./ipc";
import { Menu } from "./Menu";
import { useShortcut, withKey } from "./ShortcutsContext";
import { CLICK_SLOP, DRAG_THRESHOLD, isDrag, nearestCorner } from "./snippets";

interface Props {
  corner: SnippetCorner;
  /** Menu snippet sedang terbuka; klik tombol lagi menutupnya. */
  open: boolean;
  onToggle: () => void;
  onManage: () => void;
  onCorner: (corner: SnippetCorner) => void;
  onHide: () => void;
}

/**
 * Tombol "Snippet" mengambang di atas terminal, seperti versi Java. Klik membuka menu snippet, klik lagi menutupnya.
 * Tombolnya transparan sampai ditunjuk, supaya tidak mengganggu output di belakangnya. Tombolnya bisa diseret
 * dan menempel ke sudut terdekat (disimpan untuk semua tab), supaya tidak menutupi output yang sedang dibaca. Klik
 * kanan membuka menu kecil untuk membuka snippet, Kelola snippet, atau menyembunyikan tombol.
 */
export function SnippetButton({ corner, open, onToggle, onManage, onCorner, onHide }: Props) {
  const t = useMessages().snippets;
  const menuKey = useShortcut("snippetMenu");
  const manageKey = useShortcut("openSnippets");
  const button = useRef<HTMLButtonElement>(null);
  /** Titik tekan; `null` = tidak sedang ditekan. */
  const press = useRef<{ x: number; y: number } | null>(null);
  /** Klik yang ikut terpicu setelah seret selesai tidak boleh membuka menu. */
  const dragged = useRef(false);
  const [dragging, setDragging] = useState(false);
  const [context, setContext] = useState<{ x: number; y: number } | null>(null);

  const onPointerDown = (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) {
      return;
    }
    press.current = { x: event.clientX, y: event.clientY };
    dragged.current = false;
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const onPointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    const start = press.current;
    if (!start) {
      return;
    }
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (!dragging && !isDrag(dx, dy, DRAG_THRESHOLD)) {
      return;
    }
    setDragging(true);
    event.currentTarget.style.translate = `${dx}px ${dy}px`;
  };

  const onPointerUp = (event: PointerEvent<HTMLButtonElement>) => {
    const start = press.current;
    press.current = null;
    if (!start || !dragging) {
      return;
    }
    const element = event.currentTarget;
    const box = element.getBoundingClientRect();
    const area = element.offsetParent?.getBoundingClientRect();
    element.style.translate = "";
    setDragging(false);
    dragged.current = true;
    if (!area) {
      return;
    }
    const target = nearestCorner(area, { x: box.left + box.width / 2, y: box.top + box.height / 2 });
    if (target !== corner) {
      onCorner(target);
    } else if (!isDrag(event.clientX - start.x, event.clientY - start.y, CLICK_SLOP)) {
      // Hanya tergeser sedikit dan kembali ke sudut yang sama: maksud user adalah klik.
      onToggle();
    }
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className="button snippet-fab"
        data-corner={corner}
        data-dragging={dragging || undefined}
        aria-expanded={open}
        aria-label={t.fab}
        data-tip={withKey(t.fabTip, menuKey)}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={(event) => {
          press.current = null;
          event.currentTarget.style.translate = "";
          setDragging(false);
        }}
        onClick={() => {
          if (dragged.current) {
            dragged.current = false;
            return;
          }
          onToggle();
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          setContext({ x: event.clientX, y: event.clientY });
        }}
      >
        <Icon name="snippet" size={14} />
        {t.fab}
      </button>
      {context && (
        <Menu
          label={t.fabMenu}
          at={context}
          groups={[
            [
              { icon: "snippet", label: t.fabOpen, keys: menuKey, run: () => !open && onToggle() },
              { icon: "settings", label: t.manage, keys: manageKey, run: onManage },
            ],
            [{ icon: "close", label: t.fabHide, run: onHide }],
          ]}
          onClose={() => {
            setContext(null);
            button.current?.focus();
          }}
        />
      )}
    </>
  );
}
