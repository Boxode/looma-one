import { useState, type FormEvent, type ReactNode } from 'react';
import type { AccountProvider } from '@/services/account/displayName';
import { openWeb } from '@/services/install/installService';
import { useAccountStore } from '@/store/useAccountStore';
import { GitHubMark, GoogleMark, MicrosoftMark } from './marks';

const label = 'font-mono text-[10px] tracking-[0.14em] text-looma-muted-strong uppercase';
const field =
  'mt-1.5 w-full rounded-md border border-looma-hairline-strong bg-[#05070e]/60 px-3.5 py-2.5 text-[14px] text-looma-text placeholder:text-looma-muted transition-[border-color,box-shadow] focus:border-looma-star focus:shadow-[0_0_0_3px_rgba(255,244,224,0.08)] focus:outline-none';
const providerBtn =
  'flex flex-1 items-center justify-center gap-2 rounded-md border border-looma-hairline-strong bg-[#05070e]/40 px-3 py-2.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-all hover:-translate-y-0.5 hover:border-[var(--looma-hairline-star)] hover:text-looma-text disabled:opacity-50 disabled:hover:translate-y-0';
const PROVIDERS: { id: AccountProvider; label: string; mark: ReactNode }[] = [
  { id: 'google', label: 'Google', mark: <GoogleMark /> },
  { id: 'microsoft', label: 'Microsoft', mark: <MicrosoftMark /> },
  { id: 'github', label: 'GitHub', mark: <GitHubMark /> },
];

export function SignInForm() {
  const { busy, error, signInWithPassword, signInWithProvider, cancelProvider } = useAccountStore();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [show, setShow] = useState(false);
  const waitingBrowser = busy !== null && busy !== 'password' && busy !== 'mfa';

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (email.trim() && password) void signInWithPassword(email, password);
  };

  return (
    <div className="grid gap-5">
      <form onSubmit={submit} className="grid gap-4" aria-label="Iniciar sesión con correo">
        <label className={label}>
          Correo
          <input className={field} type="email" autoComplete="email" placeholder="tu@correo.com" value={email} onChange={(e) => setEmail(e.target.value)} required disabled={busy !== null} />
        </label>
        <div>
          <div className="flex items-center justify-between">
            <label htmlFor="looma-pass" className={label}>
              Contraseña
            </label>
            <button type="button" onClick={() => void openWeb('forgot-password')} className="font-mono text-[10px] tracking-[0.08em] text-looma-muted uppercase hover:text-looma-star">
              ¿Olvidaste tu contraseña?
            </button>
          </div>
          <div className="relative">
            <input id="looma-pass" className={`${field} pr-16`} type={show ? 'text' : 'password'} autoComplete="current-password" placeholder="••••••••" value={password} onChange={(e) => setPassword(e.target.value)} required disabled={busy !== null} />
            <button type="button" onClick={() => setShow((v) => !v)} aria-pressed={show} className="absolute inset-y-0 right-0 mt-1.5 px-3.5 font-mono text-[10px] tracking-wider text-looma-muted uppercase hover:text-looma-text">
              {show ? 'Ocultar' : 'Ver'}
            </button>
          </div>
        </div>
        <button
          type="submit"
          disabled={busy !== null || !email.trim() || !password}
          className="mt-1 inline-flex h-11 items-center justify-center rounded-md border border-looma-star bg-looma-star font-mono text-[12px] font-semibold tracking-[0.09em] text-looma-star-ink uppercase shadow-[0_12px_32px_-8px_rgba(255,244,224,0.35)] transition-all hover:-translate-y-0.5 hover:opacity-95 disabled:translate-y-0 disabled:opacity-50 disabled:shadow-none"
        >
          {busy === 'password' ? 'Entrando…' : 'Iniciar sesión'}
        </button>
      </form>

      <div className="flex items-center gap-3" aria-hidden="true">
        <span className="h-px flex-1 bg-looma-hairline" />
        <span className="font-mono text-[10px] tracking-[0.16em] text-looma-muted uppercase">o continúa con</span>
        <span className="h-px flex-1 bg-looma-hairline" />
      </div>

      <div>
        <div className="flex gap-2">
          {PROVIDERS.map((p) => (
            <button key={p.id} type="button" className={providerBtn} disabled={busy !== null} onClick={() => void signInWithProvider(p.id)}>
              {p.mark}
              {busy === p.id ? 'Abriendo…' : p.label}
            </button>
          ))}
        </div>
        {waitingBrowser && (
          <p role="status" className="mt-3 text-[12px] text-looma-muted-strong">
            Termina el acceso en tu navegador y vuelve aquí.{' '}
            <button type="button" onClick={() => void cancelProvider()} className="underline underline-offset-2 hover:text-looma-text">
              Cancelar
            </button>
          </p>
        )}
      </div>

      {error && (
        <p role="alert" className="rounded-md border border-looma-rose/40 bg-looma-rose/10 px-3 py-2 text-[12px] leading-snug text-looma-rose">
          {error}
        </p>
      )}

      <p className="border-t border-looma-hairline pt-4 text-center text-[12px] text-looma-muted-strong">
        ¿No tienes cuenta?{' '}
        <button type="button" onClick={() => void openWeb('signup')} className="font-medium text-looma-star hover:underline">
          Créala en la web
        </button>
      </p>
    </div>
  );
}
