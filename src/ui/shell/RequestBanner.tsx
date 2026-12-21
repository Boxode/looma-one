import { deriveAppState } from '@/services/catalog/appState';
import { describeRequest } from '@/services/deeplink/requestStatus';
import { useInstallStore } from '@/store/useInstallStore';
import { useShellStore } from '@/store/useShellStore';
import { useSuiteStore } from '@/store/useSuiteStore';

/** Aviso de una petición recibida por `looma://`. No instala nada: la persona confirma pulsando el botón de la app. */
export function RequestBanner() {
  const request = useShellStore((s) => s.request);
  const dismiss = useShellStore((s) => s.dismissRequest);
  const { catalog, installed, info } = useSuiteStore();
  const launch = useInstallStore((s) => s.launch);
  if (!request || request.action !== 'install') return null;

  const app = catalog?.apps.find((a) => a.id === request.appId);
  const state = app ? deriveAppState(app, installed[app.id], info?.os ?? 'windows') : undefined;
  const view = describeRequest(request, app, state);
  if (!view) return null;

  const btn = 'font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase hover:text-looma-text';
  return (
    <div role="status" className="flex items-center justify-between gap-4 border-b border-[var(--looma-hairline-star)] bg-[var(--looma-star-soft)] px-6 py-2.5 text-[13px]">
      <span>{view.text}</span>
      <span className="flex shrink-0 gap-4">
        {view.canOpen && (
          <button type="button" onClick={() => void launch(request.appId)} className={btn}>
            Abrir
          </button>
        )}
        <button type="button" onClick={dismiss} className={btn}>
          Cerrar
        </button>
      </span>
    </div>
  );
}
