import clsx from 'clsx';
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import type { SuiteAppId } from '@/config/app';
import { deriveAppState, STATE_LABEL } from '@/services/catalog/appState';
import { pickInstaller } from '@/services/catalog/installers';
import { formatBytes } from '@/services/format';
import type { Task } from '@/store/useInstallStore';
import type { CatalogApp, InstalledInfo } from '@/types/catalog';

/** Colores de cada app (misma firma que su icono). */
const BRAND: Record<SuiteAppId, { bar: string; glow: string }> = {
  'looma-docs': { bar: 'linear-gradient(90deg, #2f6bff, #22d3ee)', glow: 'rgba(47,107,255,0.55)' },
  'looma-sheets': { bar: 'linear-gradient(90deg, #059669, #34d399)', glow: 'rgba(16,185,129,0.5)' },
  'looma-slides': { bar: 'linear-gradient(90deg, #ea580c, #fbbf24)', glow: 'rgba(249,115,22,0.5)' },
  'looma-pdf': { bar: 'linear-gradient(90deg, #e11d48, #fb7185)', glow: 'rgba(244,63,94,0.5)' },
};

export const logoOf = (id: string) => `/${id}-logo.svg`;

interface Props {
  appId: SuiteAppId;
  app: CatalogApp;
  installed: InstalledInfo | undefined;
  os: string;
  task: Task;
  highlight?: boolean;
  footer?: ReactNode;
}

export function SuiteAppCard({ appId, app, installed, os, task, highlight = false, footer }: Props) {
  const state = deriveAppState(app, installed, os);
  const installer = pickInstaller(app.platforms, os);
  const isInstalled = !!installed?.installed;
  const comingSoon = state.kind === 'coming-soon';
  const brand = BRAND[appId];

  // Pequeña celebración sólo cuando pasa de «no instalada» a «instalada» mientras se mira la pantalla.
  const was = useRef(isInstalled);
  const [celebrate, setCelebrate] = useState(false);
  useEffect(() => {
    if (!was.current && isInstalled) {
      setCelebrate(true);
      const t = window.setTimeout(() => setCelebrate(false), 1800);
      was.current = true;
      return () => window.clearTimeout(t);
    }
    was.current = isInstalled;
  }, [isInstalled]);

  const downloading = task.status === 'running' && task.phase === 'downloading' && task.total > 0;
  const pct = downloading ? Math.min(1, task.received / task.total) : 0;
  const fill = isInstalled ? 1 : task.status === 'running' ? Math.max(0.06, pct) : 0;

  return (
    <article
      style={{ '--glow': brand.glow } as CSSProperties}
      className={clsx(
        'group relative flex flex-col overflow-hidden border bg-looma-surface transition-[border-color,box-shadow] duration-500',
        highlight ? 'border-[var(--looma-hairline-star)]' : isInstalled ? 'border-looma-hairline-strong' : 'border-looma-hairline',
      )}
    >
      {/* Resplandor de fondo: sólo cuando la app está instalada. */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -top-16 left-1/2 h-48 w-48 -translate-x-1/2 rounded-full blur-3xl transition-opacity duration-700"
        style={{ background: brand.glow, opacity: isInstalled ? 0.38 : 0 }}
      />
      {/* La rayita: gris apagada → se enciende con color. */}
      <div className="relative h-[3px] bg-looma-hairline" aria-hidden="true">
        <div
          className={clsx('absolute inset-y-0 left-0 w-full origin-left transition-transform duration-700 ease-out', celebrate && 'looma-ignite')}
          style={{ background: brand.bar, transform: `scaleX(${fill})` }}
        />
      </div>

      <div className="relative flex flex-1 flex-col gap-4 p-5">
        <div className="flex items-start justify-between gap-3">
          <div className="relative grid h-[72px] w-[72px] shrink-0 place-items-center">
            {celebrate && <span aria-hidden="true" className="looma-ring absolute inset-0 rounded-full border-2" style={{ borderColor: brand.glow }} />}
            <img
              src={logoOf(appId)}
              alt=""
              draggable={false}
              className={clsx(
                'h-[72px] w-[72px] object-contain transition-[filter,opacity,transform] duration-700',
                isInstalled ? 'opacity-100 drop-shadow-[0_6px_18px_var(--glow)] group-hover:scale-105' : 'opacity-40 grayscale',
                celebrate && 'looma-pop',
              )}
            />
          </div>
          <span
            className={clsx(
              'border px-2 py-0.5 font-mono text-[10px] tracking-wider uppercase transition-colors duration-500',
              state.kind === 'up-to-date' && 'border-looma-emerald/50 text-looma-emerald',
              state.kind === 'update-available' && 'border-looma-amber/50 text-looma-amber',
              state.kind === 'not-installed' && 'border-looma-accent/40 text-looma-accent',
              !['up-to-date', 'update-available', 'not-installed'].includes(state.kind) && 'border-looma-hairline-strong text-looma-muted',
            )}
          >
            {celebrate ? '✓ Instalada' : STATE_LABEL[state.kind]}
          </span>
        </div>

        <div>
          <h3 className={clsx('font-serif text-3xl leading-none transition-colors duration-500', isInstalled ? 'text-looma-text' : 'text-looma-muted-strong')}>{app.name}</h3>
          <p className="mt-2 text-[13px] leading-relaxed text-looma-muted-strong">{app.descriptionEs}</p>
        </div>

        <dl className="mt-auto grid grid-cols-2 gap-x-4 gap-y-1 border-t border-looma-hairline pt-3 font-mono text-[11px] text-looma-muted">
          <dt>Instalada</dt>
          <dd className="text-right text-looma-muted-strong">{isInstalled ? (state.installedVersion ?? 'versión desconocida') : '—'}</dd>
          <dt>Última versión</dt>
          <dd className="text-right text-looma-muted-strong">{app.status === 'available' ? app.version : '—'}</dd>
          {installer && !comingSoon && (
            <>
              <dt>Descarga</dt>
              <dd className="text-right text-looma-muted-strong">{formatBytes(installer.sizeBytes)}</dd>
            </>
          )}
        </dl>
        {footer}
      </div>
    </article>
  );
}
