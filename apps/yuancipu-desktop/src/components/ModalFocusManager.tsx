import { useEffect } from "react";

const modalSelector = '[role="dialog"][aria-modal="true"]';
const focusableSelector = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(",");

function visibleDialogs() {
  return Array.from(document.querySelectorAll<HTMLElement>(modalSelector))
    .filter((element) => element.getClientRects().length > 0);
}

function focusableElements(dialog: HTMLElement) {
  return Array.from(dialog.querySelectorAll<HTMLElement>(focusableSelector))
    .filter((element) => element.getClientRects().length > 0 && element.getAttribute("aria-hidden") !== "true");
}

export function ModalFocusManager() {
  useEffect(() => {
    let activeDialog: HTMLElement | null = null;
    let previousFocus: HTMLElement | null = null;

    const moveFocusIntoDialog = (dialog: HTMLElement) => {
      queueMicrotask(() => {
        if (activeDialog !== dialog || dialog.contains(document.activeElement)) return;
        (focusableElements(dialog)[0] ?? dialog).focus();
      });
    };

    const syncActiveDialog = () => {
      const dialogs = visibleDialogs();
      const next = dialogs[dialogs.length - 1] ?? null;
      if (next === activeDialog) return;

      if (!activeDialog && next && document.activeElement instanceof HTMLElement) {
        previousFocus = document.activeElement;
      }
      activeDialog = next;
      if (activeDialog) {
        if (!activeDialog.hasAttribute("tabindex")) activeDialog.tabIndex = -1;
        moveFocusIntoDialog(activeDialog);
      } else {
        const target = previousFocus;
        previousFocus = null;
        queueMicrotask(() => {
          if (!activeDialog && target?.isConnected) target.focus();
        });
      }
    };

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Tab" || !activeDialog) return;
      const items = focusableElements(activeDialog);
      if (!items.length) {
        event.preventDefault();
        activeDialog.focus();
        return;
      }
      const first = items[0];
      const last = items[items.length - 1];
      const focused = document.activeElement;
      if (event.shiftKey && (focused === first || !activeDialog.contains(focused))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (focused === last || !activeDialog.contains(focused))) {
        event.preventDefault();
        first.focus();
      }
    };

    const observer = new MutationObserver(syncActiveDialog);
    observer.observe(document.body, { childList: true, subtree: true });
    document.addEventListener("keydown", onKeyDown, true);
    syncActiveDialog();
    return () => {
      observer.disconnect();
      document.removeEventListener("keydown", onKeyDown, true);
    };
  }, []);

  return null;
}
