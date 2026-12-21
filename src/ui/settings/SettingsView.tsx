import { useEffect, useState } from 'react';
import { APP_VERSION } from '@/config/app';
import { isNewer } from '@/services/catalog/versioning';
import { formatBytes } from '@/services/format';
import { deepLinkLabel } from '@/services/settings/settingsService';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useSuiteStore } from '@/store/useSuiteStore';

const secondary = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text disabled:opacity-50';
const primary = 'border border-looma-star bg-looma-star px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase transition-opacity hover:opacity-90 disabled:opacity-50';
const card = 'mt-4 border border-looma-hairline bg-looma-surface p-4';

export function SelfUpdateNotice() {
  const catalog = useSuiteStore((s) => s.catalog);
  const { update, startSelfUpdate, diag } = useSettingsStore();
  const next = catalog?.launcher && catalog.launcher.status === 'available' && isNewer(catalog.launcher.version, APP_VERSION) ? catalog.launcher.version : null;
  const pct = update.progress && update.progress.total > 0 ? Math.min(100, Math.round((update.progress.received / update.progress.total) * 100)) : 0;
  if (!next) return <p className="text-[13px] text-looma-muted-strong">Tienes la versión más reciente de Looma One ({APP_VERSION}).</p>;
  return (
    <div>
      <p className="text-[13px] text-looma-text">
        Hay una versión nueva: <strong>{next}</strong> (tienes {APP_VERSION}).
      </p>
      {diag?.portable ? (
        <p className="mt-1 text-[12px] text-looma-muted-strong">La edición portable no se actualiza sola: descarga la versión nueva desde getlooma.one.</p>
      ) : (
        <>
          <p className="mt-1 text-[12px] text-looma-muted-strong">Se descarga, se verifica con su huella sha256 y se instala; Looma One se cierra para terminar y tendrás que abrirlo de nuevo.</p>
          <div className="mt-2 flex items-center gap-3">
            <button type="button" className={primary} disabled={update.status === 'running' || update.status === 'done'} onClick={() => void startSelfUpdate()}>
              {update.status === 'running' ? 'Actualizando…' : `Actualizar a ${next}`}
            </button>
            {update.status === 'running' && update.progress && <span className="font-mono text-[11px] text-looma-muted-strong">{update.progress.phase === 'downloading' ? `Descargando ${pct}%` : update.progress.phase === 'verifying' ? 'Verificando…' : 'Instalando…'}</span>}
          </div>
        </>
      )}
      {update.message && (
        <p role={update.status === 'error' ? 'alert' : 'status'} className={update.status === 'error' ? 'mt-2 text-[12px] text-looma-rose' : 'mt-2 text-[12px] text-looma-emerald'}>
          {update.message}
        </p>
      )}
    </div>
  );
}

export function SettingsView() {
  const { diag, deepLink, error, notice, busy, refresh, setDeepLink, openFolder, clearCache } = useSettingsStore();
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const copy = async () => {
    if (!diag) return;
    try {
      await navigator.clipboard.writeText(diag.report);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      /* sin permiso de portapapeles: el informe sigue visible para seleccionarlo */
    }
  };

  return (
    <section className="w-full px-8 py-10 2xl:px-14">
      <p className="font-mono text-[11px] tracking-[0.16em] text-looma-muted uppercase">Looma One · Ajustes</p>
      <h1 className="mt-2 font-serif text-4xl text-looma-text">Ajustes y diagnóstico</h1>
      {error && (
        <p role="alert" className="mt-4 text-[12px] text-looma-rose">
          {error}
        </p>
      )}
      {notice && (
        <p role="status" className="mt-4 text-[12px] text-looma-emerald">
          {notice}
        </p>
      )}

      <div className="grid items-start gap-x-4 xl:grid-cols-2">
      <div className={card}>
        <h2 className="font-serif text-xl text-looma-text">Actualización de Looma One</h2>
        <div className="mt-2">
          <SelfUpdateNotice />
        </div>
        {diag?.portable && <p className="mt-2 font-mono text-[11px] text-looma-amber">Edición portable: todo se guarda junto al programa y nada se instala en el sistema.</p>}
      </div>

      <div className={card}>
        <h2 className="font-serif text-xl text-looma-text">Enlaces looma://</h2>
        <p className="mt-1 text-[12px] text-looma-muted-strong">Permiten que los botones «Abrir en Looma One» de la web y de las apps te traigan aquí.</p>
        <p className="mt-2 font-mono text-[11px] text-looma-muted">{deepLink ? deepLinkLabel(deepLink.state) : 'Comprobando…'}</p>
        {deepLink?.canChange && (
          <div className="mt-3 flex flex-wrap items-center gap-2">
            {deepLink.state !== 'registered' ? (
              <button type="button" className={secondary} disabled={busy} onClick={() => void setDeepLink(true)} title="Escribe el protocolo looma:// en el registro de tu usuario, apuntando a este programa">
                Registrar en este equipo
              </button>
            ) : (
              <button type="button" className={secondary} disabled={busy} onClick={() => void setDeepLink(false)}>
                Quitar registro
              </button>
            )}
            {diag?.portable && <span className="text-[11px] text-looma-muted">Si mueves o borras esta carpeta, el enlace dejará de funcionar.</span>}
          </div>
        )}
      </div>

      <div className={card}>
        <h2 className="font-serif text-xl text-looma-text">Datos y caché</h2>
        <p className="mt-1 break-all font-mono text-[11px] text-looma-muted">{diag?.suiteDir ?? '—'}</p>
        <p className="mt-1 text-[12px] text-looma-muted-strong">Aquí viven los modelos, las listas de recientes y la configuración compartida con las apps. Las claves no están aquí: están en el llavero del sistema.</p>
        <div className="mt-3 flex flex-wrap gap-2">
          <button type="button" className={secondary} onClick={() => void openFolder('suite')}>
            Abrir carpeta de datos
          </button>
          <button type="button" className={secondary} onClick={() => void openFolder('logs')}>
            Abrir registros
          </button>
          <button type="button" className={secondary} disabled={busy || !diag || diag.installerCacheBytes === 0} onClick={() => void clearCache()} title="Se vuelven a descargar y verificar cuando hagan falta">
            Vaciar instaladores descargados ({diag ? formatBytes(diag.installerCacheBytes) : '—'})
          </button>
        </div>
      </div>

      <div className={card}>
        <h2 className="font-serif text-xl text-looma-text">Diagnóstico</h2>
        <p className="mt-1 text-[12px] text-looma-muted-strong">Versiones, estados y recuentos para pedir ayuda. No incluye claves, tokens ni el contenido de tus documentos, y tu carpeta personal aparece como «~».</p>
        {diag ? (
          <pre className="mt-3 max-h-64 overflow-auto whitespace-pre-wrap border border-looma-hairline bg-looma-bg p-3 font-mono text-[11px] leading-relaxed text-looma-muted-strong">{diag.report}</pre>
        ) : (
          <p className="mt-3 text-[13px] text-looma-muted">Disponible en la aplicación de escritorio.</p>
        )}
        <div className="mt-3 flex gap-2">
          <button type="button" className={primary} disabled={!diag} onClick={() => void copy()}>
            {copied ? 'Copiado' : 'Copiar informe'}
          </button>
          <button type="button" className={secondary} onClick={() => void refresh()}>
            Actualizar
          </button>
        </div>
      </div>
      </div>
    </section>
  );
}
