import { Clock } from "lucide-react";

interface PlaceholderPageProps {
  title: string;
  description: string;
  badge: string;
}

export function PlaceholderPage({ title, description, badge }: PlaceholderPageProps) {
  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2.5">
        <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
        <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-0.5 text-xs text-[var(--fp-muted)]">
          <Clock className="h-3 w-3" aria-hidden="true" />
          {badge}
        </span>
      </div>
      <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-8 text-sm text-[var(--fp-muted)]">
        {description}
      </div>
    </div>
  );
}
