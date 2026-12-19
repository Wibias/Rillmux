import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import type { HelixStream } from "../lib/twitch/helix";
import { StreamActionsMenuPanel } from "./StreamActionsMenuPanel";
import { useStreamMenuPosition } from "./useStreamMenuPosition";
import "./StreamActionsMenu.css";

function moveMenuFocus(panel: HTMLElement, event: KeyboardEvent) {
  const items = Array.from(panel.querySelectorAll<HTMLElement>('[role="menuitem"]'));
  if (!items.length) return;
  const index = items.findIndex((item) => item === event.target);
  const positions: Record<string, number> = {
    ArrowDown: (index + 1) % items.length,
    ArrowUp: (index - 1 + items.length) % items.length,
    Home: 0,
    End: items.length - 1,
  };
  const next = positions[event.key];
  if (typeof next !== "number") return;
  event.preventDefault();
  items[next]?.focus();
}

export function StreamActionsMenu({
  stream,
  pinned = false,
  onWatch,
  onTogglePin,
}: {
  stream: HelixStream;
  pinned?: boolean;
  onWatch?: (stream: HelixStream) => void;
  onTogglePin?: (login: string) => void;
}) {
  const { t } = useTranslation(["routes"]);
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const focusLast = useRef(false);
  const menuId = `${useId()}-stream-menu`;
  const position = useStreamMenuPosition(open, triggerRef, panelRef);

  useEffect(() => {
    if (!open) return;
    const onOutside = (event: Event) => {
      const target = event.target as Node;
      if (
        !rootRef.current?.contains(target) &&
        !panelRef.current?.contains(target)
      ) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      const panel = panelRef.current;
      if (!panel) return;
      if (event.key === "Escape" || event.key === "Tab") {
        if (event.key === "Escape") event.preventDefault();
        triggerRef.current?.focus();
        setOpen(false);
      } else if (panel.contains(event.target as Node)) {
        moveMenuFocus(panel, event);
      }
    };
    document.addEventListener("pointerdown", onOutside);
    document.addEventListener("focusin", onOutside);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onOutside);
      document.removeEventListener("focusin", onOutside);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const positioned = Boolean(position);
  useEffect(() => {
    if (!open || !positioned) return;
    const items = panelRef.current?.querySelectorAll<HTMLElement>('[role="menuitem"]');
    if (items?.length) items[focusLast.current ? items.length - 1 : 0]?.focus();
  }, [open, positioned]);

  return (
    <div className="stream-menu" ref={rootRef}>
      <button
        type="button"
        ref={triggerRef}
        className="stream-menu__trigger"
        aria-expanded={open}
        aria-haspopup="menu"
        aria-controls={open ? menuId : undefined}
        aria-label={t("routes:streamMoreFor", { channel: stream.user_name })}
        onKeyDown={(event) => {
          if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
          event.preventDefault();
          focusLast.current = event.key === "ArrowUp";
          setOpen(true);
        }}
        onClick={(event) => {
          event.stopPropagation();
          focusLast.current = false;
          setOpen((value) => !value);
        }}
      >
        <span aria-hidden="true">⋮</span>
      </button>
      {open
        ? createPortal(
            <StreamActionsMenuPanel
              menuId={menuId}
              panelRef={panelRef}
              position={position}
              stream={stream}
              pinned={pinned}
              onWatch={onWatch}
              onTogglePin={onTogglePin}
              onClose={() => {
                triggerRef.current?.focus();
                setOpen(false);
              }}
            />,
            document.body,
          )
        : null}
    </div>
  );
}
