import type { ButtonHTMLAttributes } from "react";
import { cn } from "@/utils/cn";

type Variant = "primary" | "secondary" | "ghost" | "danger";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
}

const VARIANT_CLASSES: Record<Variant, string> = {
  primary:
    "bg-[var(--fp-accent)] text-[var(--fp-accent-fg)] hover:brightness-110 border border-transparent",
  secondary:
    "bg-[var(--fp-elevated)] text-[var(--fp-text)] border border-[var(--fp-border)] hover:border-[var(--fp-accent)]",
  ghost:
    "bg-transparent text-[var(--fp-muted)] border border-transparent hover:bg-[var(--fp-elevated)] hover:text-[var(--fp-text)]",
  danger:
    "bg-transparent text-[var(--fp-danger)] border border-[var(--fp-danger)] hover:bg-[var(--fp-danger)] hover:text-[var(--fp-bg)]",
};

export function Button({
  variant = "secondary",
  className,
  type = "button",
  ...props
}: ButtonProps) {
  return (
    <button
      type={type}
      className={cn(
        "inline-flex min-h-8 items-center justify-center gap-2 rounded-md px-3 py-1.5 text-sm font-medium transition-colors disabled:opacity-50 disabled:pointer-events-none cursor-pointer",
        VARIANT_CLASSES[variant],
        className,
      )}
      {...props}
    />
  );
}
