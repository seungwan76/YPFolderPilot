import {
  Activity,
  Columns2,
  FolderKanban,
  History,
  LayoutDashboard,
  Settings,
  ShieldCheck,
} from "lucide-react";
import type { ReactNode } from "react";
import type { Dict } from "@/i18n";
import { cn } from "@/utils/cn";

export type NavPage = "dashboard" | "analysis" | "preview" | "history" | "settings";

interface AppShellProps {
  dict: Dict;
  activePage: NavPage;
  onNavigate: (page: NavPage) => void;
  selectedRoot: string | null;
  statusText: string;
  children: ReactNode;
}

export function AppShell({
  dict,
  activePage,
  onNavigate,
  selectedRoot,
  statusText,
  children,
}: AppShellProps) {
  const navItems: Array<{ id: NavPage; label: string; icon: typeof LayoutDashboard }> = [
    { id: "dashboard", label: dict.nav.dashboard, icon: LayoutDashboard },
    { id: "analysis", label: dict.nav.analysis, icon: Activity },
    { id: "preview", label: dict.nav.preview, icon: Columns2 },
    { id: "history", label: dict.nav.history, icon: History },
    { id: "settings", label: dict.nav.settings, icon: Settings },
  ];

  return (
    <div className="flex h-full flex-col bg-[var(--fp-bg)] text-[var(--fp-text)]">
      {/* Top explorer-style header bar */}
      <header className="flex h-12 shrink-0 items-center justify-between gap-4 border-b border-[var(--fp-border)] bg-[var(--fp-sidebar)] px-4">
        <div className="flex items-center gap-2.5">
          <FolderKanban className="h-5 w-5 text-[var(--fp-accent)]" aria-hidden="true" />
          <span className="text-sm font-semibold tracking-tight">{dict.app.name}</span>
          <span className="hidden text-xs text-[var(--fp-muted)] sm:inline">
            {dict.app.tagline}
          </span>
        </div>

        <div className="flex items-center gap-3 text-xs">
          {selectedRoot && (
            <span
              className="hidden max-w-xs truncate rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-0.5 text-[var(--fp-text)] md:inline"
              title={selectedRoot}
            >
              {selectedRoot}
            </span>
          )}
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-accent-soft)] px-2 py-0.5 font-medium text-[var(--fp-accent)]">
            <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
            {dict.app.offlineBadge}
          </span>
        </div>
      </header>

      {/* Body: Left navigation sidebar + Main content */}
      <div className="flex min-h-0 flex-1">
        <aside className="flex w-52 shrink-0 flex-col border-r border-[var(--fp-border)] bg-[var(--fp-sidebar)] p-2">
          <nav aria-label={dict.nav.primaryLabel} className="flex flex-col gap-1">
            {navItems.map(({ id, label, icon: Icon }) => {
              const active = activePage === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => onNavigate(id)}
                  aria-current={active ? "page" : undefined}
                  className={cn(
                    "flex min-h-9 items-center gap-2.5 rounded-md px-3 py-1.5 text-left text-sm transition-colors cursor-pointer",
                    active
                      ? "bg-[var(--fp-accent-soft)] font-medium text-[var(--fp-accent)] border border-[var(--fp-accent)]"
                      : "text-[var(--fp-muted)] border border-transparent hover:bg-[var(--fp-elevated)] hover:text-[var(--fp-text)]",
                  )}
                >
                  <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                  <span>{label}</span>
                </button>
              );
            })}
          </nav>
        </aside>

        <main className="fp-scroll min-w-0 flex-1 overflow-y-auto p-5">{children}</main>
      </div>

      {/* Bottom status bar */}
      <footer className="flex h-7 shrink-0 items-center justify-between border-t border-[var(--fp-border)] bg-[var(--fp-sidebar)] px-4 text-xs text-[var(--fp-muted)]">
        <span aria-live="polite">{statusText}</span>
        <span>v0.1.0 · Phase 1</span>
      </footer>
    </div>
  );
}
