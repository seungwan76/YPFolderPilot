import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";
import { Button } from "./Button";

interface DialogProps {
  open: boolean;
  title: string;
  closeLabel: string;
  onClose: () => void;
  children: ReactNode;
}

export function Dialog({ open, title, closeLabel, onClose, children }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (open && !el.open) {
      el.showModal();
    } else if (!open && el.open) {
      el.close();
    }
  }, [open]);

  return (
    <dialog
      ref={ref}
      className="fp-dialog"
      aria-labelledby="fp-dialog-title"
      onCancel={(evt) => {
        evt.preventDefault();
        onClose();
      }}
    >
      <div className="flex items-center justify-between border-b border-[var(--fp-border)] px-4 py-3">
        <h2 id="fp-dialog-title" className="text-base font-semibold">
          {title}
        </h2>
        <Button variant="ghost" onClick={onClose} aria-label={closeLabel} className="px-2">
          <X className="h-4 w-4" aria-hidden="true" />
        </Button>
      </div>
      <div className="p-4">{children}</div>
    </dialog>
  );
}
