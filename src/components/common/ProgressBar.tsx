interface ProgressBarProps {
  value: number;
  label: string;
}

export function ProgressBar({ value, label }: ProgressBarProps) {
  const clamped = Math.max(0, Math.min(100, value));
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between text-xs text-[var(--fp-muted)]">
        <span>{label}</span>
        <span className="tabular-nums font-medium text-[var(--fp-text)]">
          {Math.round(clamped)}%
        </span>
      </div>
      <progress className="fp-progress" value={clamped} max={100} aria-label={label}>
        {Math.round(clamped)}%
      </progress>
    </div>
  );
}
