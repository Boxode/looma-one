import clsx from 'clsx';
import type { ReactNode } from 'react';
import { deriveAppState, STATE_LABEL, type AppStateKind } from '@/services/catalog/appState';
import { pickInstaller } from '@/services/catalog/installers';
import { formatBytes } from '@/services/format';
import type { CatalogApp, InstalledInfo } from '@/types/catalog';

const ACCENT: Record<string, string> = {
  docs: 'linear-gradient(90deg, #2f6bff, #22d3ee)',
  sheets: 'var(--looma-emerald)',
  slides: 'var(--looma-amber)',
  pdf: 'var(--looma-rose)',
};

const BADGE: Record<AppStateKind, string> = {
  'coming-soon': 'border-looma-hairline-strong text-looma-muted',
  unsupported: 'border-looma-hairline-strong text-looma-muted',
  'pending-build': 'border-looma-hairline-strong text-looma-muted',
  'not-installed': 'border-looma-accent/40 text-looma-accent',
  'update-available': 'border-looma-amber/50 text-looma-amber',
  'up-to-date': 'border-looma-emerald/50 text-looma-emerald',
};

export function AppCard({ app, installed, os, highlight = false, footer }: { app: CatalogApp; installed: InstalledInfo | undefined; os: string; highlight?: boolean; footer?: ReactNode }) {
  const state = deriveAppState(app, installed, os);
  const installer = pickInstaller(app.platforms, os);
  const dimmed = state.kind === 'coming-soon';

  return (
    <article className={clsx('flex flex-col border bg-looma-surface', highlight ? 'border-[var(--looma-hairline-star)]' : 'border-looma-hairline', dimmed && 'opacity-70')}>
      <div className="h-[3px]" style={{ background: ACCENT[app.accent] ?? 'var(--looma-star)' }} aria-hidden="true" />
      <div className="flex flex-1 flex-col gap-3 p-5">
        <div className="flex flex-col items-start gap-2">
          <span className={clsx('border px-2 py-0.5 font-mono text-[10px] tracking-wider uppercase', BADGE[state.kind])}>{STATE_LABEL[state.kind]}</span>
          <h3 className="font-serif text-2xl leading-none text-looma-text">{app.name}</h3>
        </div>
        <p className="flex-1 text-[13px] leading-relaxed text-looma-muted-strong">{app.descriptionEs}</p>
        <dl className="grid grid-cols-2 gap-x-4 gap-y-1 border-t border-looma-hairline pt-3 font-mono text-[11px] text-looma-muted">
          <dt>Instalada</dt>
          <dd className="text-right text-looma-muted-strong">{installed?.installed ? (state.installedVersion ?? 'versión desconocida') : '—'}</dd>
          <dt>Última versión</dt>
          <dd className="text-right text-looma-muted-strong">{app.status === 'available' ? app.version : '—'}</dd>
          {installer && state.kind !== 'coming-soon' && (
            <>
              <dt>Instalador</dt>
              <dd className="text-right text-looma-muted-strong">
                {installer.installerType} · {formatBytes(installer.sizeBytes)}
              </dd>
            </>
          )}
        </dl>
        {footer}
      </div>
    </article>
  );
}
