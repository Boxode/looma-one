import clsx from 'clsx';
import type { AppState } from '@/services/catalog/appState';
import { formatBytes } from '@/services/format';
import type { Task } from '@/store/useInstallStore';
import type { CatalogApp } from '@/types/catalog';

const PHASE_LABEL: Record<string, string> = {
  downloading: 'Descargando',
  verifying: 'Verificando integridad (sha256)',
  installing: 'Instalando',
};

const primary =
  'border border-looma-star bg-looma-star px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase transition-opacity hover:opacity-90 disabled:opacity-50';
const secondary =
  'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';

interface Props {
  app: CatalogApp;
  state: AppState;
  task: Task;
  /** Hay otra operación en curso (solo se instala de una en una para no saturar el disco ni la red). */
  busyElsewhere: boolean;
  onInstall: () => void;
  /** Sin conexión: la petición se guarda y se atiende al volver. */
  offline?: boolean;
  queued?: boolean;
  onQueue?: () => void;
  onCancel: () => void;
  onRollback: (version: string) => void;
  isInstalled: boolean;
  launchError: string | null;
  onOpen: () => void;
}

export function AppActions({ app, state, task, busyElsewhere, onInstall, offline = false, queued = false, onQueue, onCancel, onRollback, isInstalled, launchError, onOpen }: Props) {
  const running = task.status === 'running';
  const pct = task.total > 0 ? Math.min(100, Math.round((task.received / task.total) * 100)) : 0;
  const canAct = state.kind === 'not-installed' || state.kind === 'update-available' || state.kind === 'up-to-date';
  const label = state.kind === 'not-installed' ? 'Instalar' : state.kind === 'update-available' ? `Actualizar a ${app.version}` : 'Reinstalar';

  return (
    <div className="mt-1 flex flex-col gap-2">
      {running && (
        <div aria-live="polite">
          <div className="flex justify-between font-mono text-[11px] text-looma-muted-strong">
            <span>{task.kind === 'rollback' ? 'Restaurando' : (PHASE_LABEL[task.phase ?? ''] ?? 'Preparando')}…</span>
            {task.phase === 'downloading' && (
              <span>
                {formatBytes(task.received)} / {formatBytes(task.total)} · {pct}%
              </span>
            )}
          </div>
          <div
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={task.phase === 'downloading' ? pct : undefined}
            className="mt-1.5 h-[3px] bg-looma-hairline"
          >
            <div
              className={clsx('h-full bg-looma-accent transition-[width]', task.phase !== 'downloading' && 'animate-pulse')}
              style={{ width: task.phase === 'downloading' ? `${pct}%` : '100%' }}
            />
          </div>
        </div>
      )}

      {task.status === 'error' && (
        <p role="alert" className="text-[12px] leading-snug text-looma-rose">
          {task.message}
        </p>
      )}
      {task.status === 'cancelled' && <p className="text-[12px] text-looma-muted">Se canceló. No se cambió nada en tu equipo.</p>}
      {task.status === 'done' && (
        <p role="status" className={clsx('text-[12px] leading-snug', task.message ? 'text-looma-amber' : 'text-looma-emerald')}>
          {task.message ?? 'Listo.'}
        </p>
      )}

      {launchError && (
        <p role="alert" className="text-[12px] leading-snug text-looma-rose">
          {launchError}
        </p>
      )}

      <div className="flex flex-wrap items-center gap-2">
        {isInstalled && !running && (
          <button type="button" className={state.kind === 'up-to-date' ? primary : secondary} onClick={onOpen}>
            Abrir
          </button>
        )}
        {canAct && !running && offline && (
          <button type="button" className={secondary} disabled={queued} onClick={onQueue} title="Sin conexión: se instalará sola, en orden, cuando vuelva internet">
            {queued ? 'En cola' : 'Poner en cola'}
          </button>
        )}
        {canAct && !running && !offline && (
          <button type="button" className={state.kind === 'not-installed' || state.kind === 'update-available' ? primary : secondary} disabled={busyElsewhere} onClick={onInstall}>
            {task.status === 'error' ? 'Reintentar' : label}
          </button>
        )}
        {running && task.phase === 'downloading' && task.kind === 'install' && (
          <button type="button" className={secondary} onClick={onCancel}>
            Cancelar
          </button>
        )}
        {!running &&
          task.rollbackVersions.slice(0, 1).map((v) => (
            <button key={v} type="button" className={secondary} disabled={busyElsewhere} onClick={() => onRollback(v)} title="Reinstala la versión anterior guardada, verificada de nuevo con su sha256">
              Volver a {v}
            </button>
          ))}
      </div>
    </div>
  );
}
