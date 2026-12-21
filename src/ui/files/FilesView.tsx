import { useEffect } from 'react';
import { SUITE_APP_NAMES } from '@/config/app';
import { MAX_ATTEMPTS, fileNote, isStuck, type RecentFile } from '@/services/files/filesService';
import { formatAge, formatBytes } from '@/services/format';
import { useFilesStore } from '@/store/useFilesStore';
import { useQueueStore } from '@/store/useQueueStore';
import { Constellation } from '@/ui/brand/Constellation';
import { logoOf } from '@/ui/apps/SuiteAppCard';

const secondary = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';
const primary = 'border border-looma-star bg-looma-star px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase transition-opacity hover:opacity-90 disabled:opacity-50';

function Row({ f }: { f: RecentFile }) {
  const { open, reveal } = useFilesStore();
  return (
    <li className="looma-rise flex flex-wrap items-center justify-between gap-3 border border-looma-hairline bg-looma-surface px-4 py-3 transition-colors hover:border-looma-hairline-strong hover:bg-looma-elevated">
      <div className="flex min-w-0 items-center gap-3">
        <img src={logoOf(f.appId)} alt="" className={f.exists ? 'h-9 w-9 shrink-0' : 'h-9 w-9 shrink-0 opacity-40 grayscale'} />
      <div className="min-w-0">
        <p className={f.exists ? 'truncate text-[14px] text-looma-text' : 'truncate text-[14px] text-looma-muted'}>{f.title}</p>
        <p className="truncate font-mono text-[11px] text-looma-muted" title={f.path}>
          {SUITE_APP_NAMES[f.appId]} · {f.updatedMs > 0 ? formatAge(f.updatedMs) : 'sin fecha'}
          {fileNote(f, formatBytes) && ` · ${fileNote(f, formatBytes)}`}
        </p>
      </div>
      </div>
      <div className="flex gap-2">
        <button type="button" className={primary} disabled={!f.exists} onClick={() => void open(f)}>
          Abrir
        </button>
        <button type="button" className={secondary} disabled={!f.exists} onClick={() => void reveal(f)}>
          Mostrar
        </button>
      </div>
    </li>
  );
}

function QueueSection() {
  const { items, online, processing, error, remove, retry, process } = useQueueStore();
  return (
    <>
      <h2 className="mt-10 font-serif text-2xl text-looma-text">Cola sin conexión</h2>
      <p className="mt-2 max-w-xl text-[12px] leading-snug text-looma-muted-strong">
        Si pides instalar o actualizar una app sin internet, queda aquí y se atiende sola, en orden, cuando vuelva la conexión. Solo se guarda la petición: la versión y el instalador se eligen (y se verifican) en ese momento.
      </p>
      <p className="mt-2 font-mono text-[11px] text-looma-muted">{online ? (processing ? 'Con conexión · atendiendo la cola…' : 'Con conexión') : 'Sin conexión · las peticiones esperan'}</p>
      {error && (
        <p role="alert" className="mt-2 text-[12px] text-looma-rose">
          {error}
        </p>
      )}
      {items.length === 0 ? (
        <p className="mt-3 text-[13px] text-looma-muted">No hay nada en espera.</p>
      ) : (
        <ul className="mt-3 grid gap-2">
          {items.map((i, n) => (
            <li key={i.id} className="flex flex-wrap items-center justify-between gap-3 border border-looma-hairline bg-looma-surface px-4 py-3">
              <div className="min-w-0">
                <p className="text-[14px] text-looma-text">
                  <img src={logoOf(i.appId)} alt="" className="mr-2 inline h-5 w-5 align-text-bottom" />
                  {n + 1}. Instalar {SUITE_APP_NAMES[i.appId]}
                </p>
                <p className={isStuck(i) || i.lastError ? 'text-[12px] text-looma-rose' : 'font-mono text-[11px] text-looma-muted'}>
                  {isStuck(i) ? `Se detuvo tras ${MAX_ATTEMPTS} intentos: ${i.lastError ?? 'error'}` : i.lastError ? `Intento ${i.attempts} falló: ${i.lastError}` : 'En espera'}
                </p>
              </div>
              <div className="flex gap-2">
                {isStuck(i) && (
                  <button type="button" className={secondary} onClick={() => void retry(i.id)}>
                    Reintentar
                  </button>
                )}
                <button type="button" className={secondary} onClick={() => void remove(i.id)}>
                  Quitar
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
      {items.length > 0 && online && !processing && (
        <div className="mt-3">
          <button type="button" className={primary} onClick={() => void process()}>
            Atender ahora
          </button>
        </div>
      )}
    </>
  );
}

export function FilesView() {
  const { recent, loaded, error, refresh } = useFilesStore();
  const refreshQueue = useQueueStore((q) => q.refresh);

  useEffect(() => {
    void refresh();
    void refreshQueue();
  }, [refresh, refreshQueue]);

  return (
    <section className="w-full px-8 py-10 2xl:px-14">
      <div className="relative overflow-hidden border border-looma-hairline bg-looma-surface px-8 py-8">
        <Constellation />
        <div className="relative flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="font-mono text-[11px] tracking-[0.16em] text-looma-muted uppercase">Looma One · Archivos</p>
            <h1 className="mt-2 font-serif text-5xl leading-none text-looma-text">Documentos recientes</h1>
            <p className="mt-3 max-w-xl text-[13px] leading-relaxed text-looma-muted-strong">
              Lo último que abriste o guardaste en cualquier app de la suite. Looma One solo lee las listas de tu equipo y nunca sube tus documentos a ningún sitio.
            </p>
          </div>
          <span className="border border-looma-emerald/50 px-2 py-0.5 font-mono text-[10px] tracking-wider text-looma-emerald uppercase">Funciona sin internet</span>
        </div>
      </div>
      {error && (
        <p role="alert" className="mt-3 text-[12px] text-looma-rose">
          {error}
        </p>
      )}
      <div className="mt-6 grid items-start gap-x-10 xl:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
      <div className="min-w-0">
      {loaded && recent.length === 0 && <p className="mt-6 border border-dashed border-looma-hairline-strong px-5 py-8 text-center text-[13px] text-looma-muted">Aún no hay documentos. Aparecerán aquí cuando abras o guardes uno en una app que ya publique sus recientes (Docs lo hace).</p>}
      <ul className="mt-6 grid gap-2">
        {recent.map((f) => (
          <Row key={`${f.appId}:${f.path}`} f={f} />
        ))}
      </ul>
      <div className="mt-2">
        <button type="button" className={secondary} onClick={() => void refresh()}>
          Actualizar lista
        </button>
      </div>
      </div>
      <div className="min-w-0 [&>h2:first-child]:mt-0 xl:border-l xl:border-looma-hairline xl:pl-8">
        <QueueSection />
      </div>
      </div>
    </section>
  );
}
