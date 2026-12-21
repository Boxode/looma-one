import clsx from 'clsx';
import { FIT_LABEL, ROLE_LABEL, SPEED_LABEL, modelAction, modelWarnings, type LocalModel } from '@/services/ai/localAiService';
import { formatBytes } from '@/services/format';

const primary = 'border border-looma-star bg-looma-star px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase transition-opacity hover:opacity-90 disabled:opacity-50';
const secondary = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';
const FIT_TONE = { smooth: 'text-looma-accent', good: 'text-looma-accent', tight: 'text-looma-amber', heavy: 'text-looma-rose' } as const;

interface Props {
  model: LocalModel;
  disabled: boolean;
  onStart: () => void;
  onStop: () => void;
  onDelete: () => void;
}

export function ModelCard({ model: m, disabled, onStart, onStop, onDelete }: Props) {
  const action = modelAction(m);
  const warnings = modelWarnings(m);
  const label = action === 'install' ? 'Instalar y encender' : action === 'start' ? 'Encender' : 'Apagar';

  return (
    <li className={clsx('border bg-looma-surface p-4', m.active ? 'border-looma-accent' : 'border-looma-hairline')}>
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <h3 className="font-serif text-xl text-looma-text">{m.name}</h3>
        {m.recommended && <span className="font-mono text-[10px] tracking-wider text-looma-star uppercase">Recomendado para tu equipo</span>}
        {m.role && <span className="font-mono text-[10px] tracking-wider text-looma-muted uppercase">{ROLE_LABEL[m.role]}</span>}
        {m.active && <span className="font-mono text-[10px] tracking-wider text-looma-accent uppercase">Encendido</span>}
      </div>
      <p className="mt-1 text-[12px] leading-snug text-looma-muted-strong">{m.description}</p>
      <p className="mt-2 font-mono text-[11px] text-looma-muted">
        <span className={FIT_TONE[m.fit]}>{FIT_LABEL[m.fit]}</span> · {SPEED_LABEL[m.speed]} (~{m.estTokensPerS} pal/s) · {formatBytes(m.sizeMb * 1_000_000)} · necesita ~{m.needsGb} GB de RAM
      </p>
      {warnings.map((w) => (
        <p key={w} role="note" className="mt-1 text-[12px] text-looma-amber">
          {w}
        </p>
      ))}
      <div className="mt-3 flex flex-wrap gap-2">
        <button type="button" className={action === 'stop' ? secondary : primary} disabled={disabled} onClick={action === 'stop' ? onStop : onStart}>
          {label}
        </button>
        {m.installed && !m.active && (
          <button type="button" className={secondary} disabled={disabled} onClick={onDelete}>
            Quitar del disco
          </button>
        )}
      </div>
    </li>
  );
}
