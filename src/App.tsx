import { useEffect } from 'react';
import { subscribeDeepLinks } from '@/services/deeplink/deepLink';
import { useShellStore } from '@/store/useShellStore';
import { RequestBanner } from '@/ui/shell/RequestBanner';
import { useSuiteStore } from '@/store/useSuiteStore';
import { subscribeInstallProgress } from '@/services/install/installService';
import { useInstallStore } from '@/store/useInstallStore';
import { useAccountStore } from '@/store/useAccountStore';
import { useLocalAiStore } from '@/store/useLocalAiStore';
import { subscribeLocalProgress } from '@/services/ai/localAiService';
import { AccountView } from '@/ui/account/AccountView';
import { AiView } from '@/ui/ai/AiView';
import { useQueueStore } from '@/store/useQueueStore';
import { FilesView } from '@/ui/files/FilesView';
import { SettingsView } from '@/ui/settings/SettingsView';
import { AppsView } from '@/ui/apps/AppsView';
import { HomeView } from '@/ui/home/HomeView';
import { SectionView } from '@/ui/shell/SectionView';
import { Sidebar } from '@/ui/shell/Sidebar';
import { TitleBar } from '@/ui/shell/TitleBar';

export default function App() {
  const section = useShellStore((s) => s.section);
  const receive = useShellStore((s) => s.receive);
  const refresh = useSuiteStore((s) => s.refresh);

  useEffect(() => {
    void refresh();
    void useAccountStore.getState().init();
  }, [refresh]);

  // Convivencia con el actualizador de cada app: al volver a la ventana se relee lo instalado (barato y local).
  useEffect(() => {
    let last = 0;
    const onFocus = () => {
      if (Date.now() - last < 15_000 || useInstallStore.getState().anyRunning()) return;
      last = Date.now();
      void useSuiteStore.getState().refreshInstalled();
    };
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, []);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    void subscribeLocalProgress((p) => useLocalAiStore.getState().setProgress(p)).then((un) => {
      if (cancelled) un();
      else stop = un;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  // Cola sin conexión: se lee al arrancar y se atiende cuando hay (o vuelve) la conexión.
  useEffect(() => {
    const q = useQueueStore.getState();
    void q.refresh().then(() => useQueueStore.getState().process());
    const up = () => useQueueStore.getState().setOnline(true);
    const down = () => useQueueStore.getState().setOnline(false);
    window.addEventListener('online', up);
    window.addEventListener('offline', down);
    return () => {
      window.removeEventListener('online', up);
      window.removeEventListener('offline', down);
    };
  }, []);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    void subscribeInstallProgress((p) => useInstallStore.getState().onProgress(p)).then((un) => {
      if (cancelled) un();
      else stop = un;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    void subscribeDeepLinks(receive).then((un) => {
      if (cancelled) un();
      else stop = un;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [receive]);

  return (
    <div className="flex h-full flex-col bg-looma-bg text-looma-text">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-auto looma-desk bg-looma-desk">
          <RequestBanner />
          {section === 'home' ? <HomeView /> : section === 'apps' ? <AppsView /> : section === 'account' ? <AccountView /> : section === 'ai' ? <AiView /> : section === 'files' ? <FilesView /> : section === 'settings' ? <SettingsView /> : <SectionView id={section} />}
        </main>
      </div>
    </div>
  );
}
