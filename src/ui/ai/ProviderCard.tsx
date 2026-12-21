import { useState, type FormEvent } from 'react';
import { keyStatus, looksLikeKey, providerReady, type ProviderInfo } from '@/services/ai/providersService';
import { useProvidersStore } from '@/store/useProvidersStore';

const field = 'min-w-0 flex-1 border border-looma-hairline-strong bg-looma-surface px-3 py-1.5 text-[13px] text-looma-text placeholder:text-looma-muted focus:border-looma-accent';
const secondary = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';
const primary = 'border border-looma-star bg-looma-star px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase transition-opacity hover:opacity-90 disabled:opacity-50';

export function ProviderCard({ p }: { p: ProviderInfo }) {
  const { busyId, tests, saveKey, removeKey, update, test } = useProvidersStore();
  const [key, setKey] = useState('');
  const [model, setModel] = useState(p.model);
  const [base, setBase] = useState(p.baseUrl);
  const busy = busyId === p.id;
  const result = tests[p.id];
  const ready = providerReady(p);

  const submitKey = async (e: FormEvent) => {
    e.preventDefault();
    if (!looksLikeKey(key)) return;
    // La clave se envía a Rust y el campo se vacía de inmediato: no se queda en la interfaz.
    const value = key;
    setKey('');
    await saveKey(p.id, value);
  };

  const modelDirty = model.trim() !== p.model;
  const baseDirty = p.editableBase && base.trim() !== p.baseUrl;

  return (
    <li className="border border-looma-hairline bg-looma-surface p-4">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h3 className="font-serif text-xl text-looma-text">{p.name}</h3>
        <span className={ready ? 'font-mono text-[10px] tracking-wider text-looma-accent uppercase' : 'font-mono text-[10px] tracking-wider text-looma-muted uppercase'}>
          {ready ? 'Listo para usar' : p.hasKey ? 'Desactivado' : 'Sin configurar'}
        </span>
      </div>
      <p className="mt-1 font-mono text-[11px] text-looma-muted">{keyStatus(p)}</p>

      <form onSubmit={(e) => void submitKey(e)} className="mt-3 flex gap-2" aria-label={`Clave de ${p.name}`}>
        <input
          type="password"
          autoComplete="off"
          spellCheck={false}
          value={key}
          onChange={(e) => setKey(e.target.value)}
          placeholder={p.hasKey ? 'Clave nueva (reemplaza la actual)' : 'Pega tu clave (API key)'}
          aria-label={`Clave de ${p.name}`}
          className={field}
          disabled={busy}
        />
        <button type="submit" className={primary} disabled={busy || !looksLikeKey(key)}>
          Guardar
        </button>
      </form>
      <p className="mt-1 text-[11px] text-looma-muted">Se guarda en el llavero de tu sistema. Looma One no la muestra ni la comparte con las apps.</p>

      <div className="mt-3 grid gap-2 sm:grid-cols-2">
        <label className="grid gap-1 text-[11px] text-looma-muted-strong">
          Modelo
          <input className={field} value={model} onChange={(e) => setModel(e.target.value)} maxLength={100} disabled={busy} />
        </label>
        {p.editableBase && (
          <label className="grid gap-1 text-[11px] text-looma-muted-strong">
            Dirección (https://… o http://127.0.0.1:…)
            <input className={field} value={base} onChange={(e) => setBase(e.target.value)} maxLength={200} disabled={busy} placeholder="https://api.ejemplo.com/v1" />
          </label>
        )}
      </div>

      <div className="mt-3 flex flex-wrap items-center gap-2">
        {(modelDirty || baseDirty) && (
          <button
            type="button"
            className={secondary}
            disabled={busy}
            onClick={() => void update(p.id, { ...(modelDirty ? { model } : {}), ...(baseDirty ? { baseUrl: base } : {}) })}
          >
            Guardar cambios
          </button>
        )}
        <button type="button" className={secondary} disabled={busy || !p.hasKey} onClick={() => void test(p.id)} title="Envía una pregunta corta al proveedor (puede consumir una fracción de tu saldo)">
          {busy ? 'Trabajando…' : 'Probar'}
        </button>
        <label className="flex items-center gap-2 text-[12px] text-looma-muted-strong">
          <input type="checkbox" checked={p.enabled} disabled={busy} onChange={(e) => void update(p.id, { enabled: e.target.checked })} />
          Activado
        </label>
        {p.hasKey && (
          <button type="button" className={secondary} disabled={busy} onClick={() => void removeKey(p.id)}>
            Quitar clave
          </button>
        )}
      </div>

      {result && (
        <p role="status" className={result.ok ? 'mt-2 text-[12px] text-looma-accent' : 'mt-2 text-[12px] text-looma-rose'}>
          {result.text}
        </p>
      )}
    </li>
  );
}
