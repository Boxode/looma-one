import { useState, type FormEvent } from 'react';
import { isTotpCode } from '@/services/account/assurance';
import { openWeb } from '@/services/install/installService';
import { useAccountStore } from '@/store/useAccountStore';

export function MfaForm() {
  const { pendingMfa, busy, error, verifyMfa, signOut } = useAccountStore();
  const [code, setCode] = useState('');
  const supported = Boolean(pendingMfa?.factorId);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (isTotpCode(code)) void verifyMfa(code);
  };

  return (
    <div>
      <p className="text-[13px] leading-relaxed text-looma-muted-strong">
        {supported
          ? 'Tu cuenta tiene verificación en dos pasos. Escribe el código de 6 dígitos de tu app autenticadora.'
          : 'Tu cuenta usa un método de verificación en dos pasos que esta app todavía no admite.'}
      </p>
      {supported && (
        <form onSubmit={submit} className="mt-4 grid gap-3" aria-label="Código de verificación">
          <input
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={6}
            value={code}
            onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))}
            aria-label="Código de 6 dígitos"
            placeholder="123456"
            className="w-40 border border-looma-hairline-strong bg-looma-surface px-3 py-2 font-mono text-lg tracking-[0.3em] text-looma-text focus:border-looma-accent"
          />
          <button
            type="submit"
            disabled={busy !== null || !isTotpCode(code)}
            className="justify-self-start border border-looma-star bg-looma-star px-3 py-2 font-mono text-[11px] tracking-wider text-looma-star-ink uppercase disabled:opacity-50"
          >
            {busy === 'mfa' ? 'Verificando…' : 'Verificar'}
          </button>
        </form>
      )}
      {error && (
        <p role="alert" className="mt-3 text-[12px] text-looma-rose">
          {error}
        </p>
      )}
      <div className="mt-5 flex gap-4 text-[12px] text-looma-muted">
        {!supported && (
          <button type="button" onClick={() => void openWeb('account')} className="underline underline-offset-2 hover:text-looma-text">
            Gestionar mi cuenta en la web
          </button>
        )}
        <button type="button" onClick={() => void signOut()} className="underline underline-offset-2 hover:text-looma-text">
          Usar otra cuenta
        </button>
      </div>
    </div>
  );
}
