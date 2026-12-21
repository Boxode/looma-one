import { SUITE_APP_IDS, SUITE_APP_NAMES } from '@/config/app';
import { useAccountStore } from '@/store/useAccountStore';
import { useShellStore } from '@/store/useShellStore';
import { useSuiteStore } from '@/store/useSuiteStore';
import { logoOf } from '@/ui/apps/SuiteAppCard';
import { CosmicBackdrop } from '@/ui/brand/CosmicBackdrop';
import { MfaForm } from './MfaForm';
import { ProfileCard } from './ProfileCard';
import { SignInForm } from './SignInForm';

const SHADOW = { textShadow: '0 2px 14px rgba(5,6,10,0.96), 0 4px 32px rgba(5,6,10,0.9)' };

export function AccountView() {
  const { configured, ready, user, pendingMfa } = useAccountStore();
  const installed = useSuiteStore((s) => s.installed);
  const go = useShellStore((s) => s.go);

  const first = user ? (user.name || user.email).split(/[\s@]/)[0] : '';
  const title = user ? (
    <>
      Hola, <span className="text-looma-star italic">{first}.</span>
    </>
  ) : pendingMfa ? (
    <>
      Un paso más: <span className="text-looma-star italic">verifica que eres tú.</span>
    </>
  ) : (
    <>
      Bienvenido de vuelta a <span className="text-looma-star italic">Looma One.</span>
    </>
  );
  const sub = user
    ? 'Tu sesión está activa. Créditos, plan y seguridad se gestionan en la web.'
    : 'Una sola cuenta para Docs, Sheets, Slides, PDF y Looma Studio: créditos de IA en la nube y tu plan, siempre contigo.';

  return (
    <section className="relative flex min-h-full overflow-hidden">
      <CosmicBackdrop />
      <div className="relative mx-auto my-auto grid w-full max-w-[1400px] items-center gap-10 px-8 py-12 lg:grid-cols-12 lg:gap-14 2xl:px-14">
        <div className="space-y-7 lg:col-span-6">
          <span className="looma-rise inline-flex items-center gap-2 rounded-full border border-[var(--looma-hairline-star)] bg-[var(--looma-star-soft)] px-3.5 py-1 font-mono text-[10px] tracking-[0.16em] text-looma-star uppercase">✦ Looma One · Cuenta</span>
          <h1 className="looma-rise font-serif text-5xl leading-[0.98] tracking-tight text-looma-text sm:text-6xl" style={SHADOW}>
            {title}
          </h1>
          <p className="looma-rise max-w-[46ch] text-[15px] leading-relaxed text-looma-muted-strong" style={SHADOW}>
            {sub}
          </p>
          <ul className="flex flex-wrap items-center gap-2.5" aria-label="Tu suite">
            {SUITE_APP_IDS.map((id) => {
              const on = installed[id]?.installed;
              return (
                <li key={id}>
                  <button
                    type="button"
                    onClick={() => go('apps')}
                    className="inline-flex items-center gap-2 rounded-[5px] border border-looma-hairline-strong bg-[#080b14]/65 px-3 py-1.5 font-mono text-[11px] text-looma-text backdrop-blur-xl transition-colors hover:border-[var(--looma-hairline-star)]"
                  >
                    <img src={logoOf(id)} alt="" className={on ? 'h-[18px] w-[18px]' : 'h-[18px] w-[18px] opacity-40 grayscale'} />
                    {SUITE_APP_NAMES[id].replace('Looma ', '')}
                  </button>
                </li>
              );
            })}
          </ul>
          <p className="inline-flex flex-wrap items-center gap-3 rounded-md border border-[var(--looma-hairline-star)] bg-[#080b14]/60 px-4 py-3 font-mono text-[11px] text-looma-muted-strong backdrop-blur-xl">
            <span className="text-looma-star">✦ OPCIONAL</span>
            <span aria-hidden="true" className="text-looma-hairline-strong">|</span>
            Sin cuenta y sin internet, todo sigue funcionando.
          </p>
        </div>

        <div className="lg:col-span-6">
          <div className="looma-rise mx-auto max-w-[460px] overflow-hidden rounded-[10px] border border-[var(--looma-hairline-star)] bg-[#080b14]/80 shadow-[0_36px_110px_-20px_rgba(0,0,0,0.9)] backdrop-blur-2xl">
            <div className="h-px w-full bg-gradient-to-r from-transparent via-[rgba(255,244,224,0.45)] to-transparent" aria-hidden="true" />
            <div className="flex items-center gap-3 border-b border-looma-hairline px-6 py-4">
              <img src="/looma-one-logo.svg" alt="" className="h-8 w-8" />
              <div>
                <p className="font-serif text-xl leading-none text-looma-text">{user ? 'Tu cuenta' : pendingMfa ? 'Verificación en dos pasos' : 'Iniciar sesión'}</p>
                <p className="mt-1 font-mono text-[10px] tracking-[0.14em] text-looma-muted uppercase">Looma One</p>
              </div>
            </div>
            <div className="p-6 sm:p-7">
              {!configured ? (
                <p role="status" className="border border-looma-amber/40 px-4 py-3 text-[13px] text-looma-amber">
                  Esta compilación no tiene configurada la cuenta de Looma. Instala la versión oficial desde getlooma.one o define las claves públicas de Supabase (ver .env.example).
                </p>
              ) : !ready ? (
                <p className="text-[13px] text-looma-muted">Comprobando tu sesión…</p>
              ) : user ? (
                <ProfileCard user={user} />
              ) : pendingMfa ? (
                <MfaForm />
              ) : (
                <SignInForm />
              )}
            </div>
          </div>
          <p className="mx-auto mt-5 max-w-[460px] text-center text-[11px] leading-relaxed text-looma-muted">
            Inicias sesión una sola vez: las apps de la suite muestran tu nombre y tu foto. Por seguridad solo se comparte tu identidad, nunca tu sesión ni tus claves.
          </p>
        </div>
      </div>
    </section>
  );
}
