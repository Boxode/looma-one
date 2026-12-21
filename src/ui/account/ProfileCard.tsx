import { openWeb } from '@/services/install/installService';
import { useAccountStore, type AccountUser } from '@/store/useAccountStore';
import { Avatar } from './Avatar';

const PROVIDER_LABEL: Record<string, string> = { email: 'Correo y contraseña', google: 'Google', github: 'GitHub', azure: 'Microsoft', microsoft: 'Microsoft' };
const btn = 'border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted-strong uppercase transition-colors hover:text-looma-text';

export function ProfileCard({ user }: { user: AccountUser }) {
  const signOut = useAccountStore((s) => s.signOut);
  return (
    <div className="looma-rise">
      <div className="flex items-center gap-4">
        <div className="relative shrink-0">
          <span aria-hidden="true" className="absolute -inset-1 rounded-full opacity-70 blur-md" style={{ background: 'linear-gradient(135deg, #2f6bff, #22d3ee)' }} />
          <Avatar name={user.name || user.email} url={user.avatarUrl} className="relative h-16 w-16 text-2xl" />
        </div>
        <div className="min-w-0">
          <p className="truncate font-serif text-3xl leading-tight text-looma-text">{user.name || user.email}</p>
          <p className="truncate font-mono text-[12px] text-looma-muted-strong">{user.email}</p>
        </div>
      </div>
      <div className="mt-5 flex flex-wrap gap-2 font-mono text-[10px] tracking-wider uppercase">
        <span className="border border-looma-emerald/50 px-2 py-0.5 text-looma-emerald">Sesión activa</span>
        <span className="border border-looma-hairline-strong px-2 py-0.5 text-looma-muted-strong">{PROVIDER_LABEL[user.provider] ?? user.provider}</span>
      </div>
      <p className="mt-5 text-[12px] leading-snug text-looma-muted-strong">
        Esta cuenta ya está vinculada a Docs, Sheets, Slides y PDF: no tienes que iniciar sesión en cada una. Ellas reciben tu nombre y tu foto, nunca tu sesión.
      </p>
      <div className="mt-6 flex flex-wrap gap-2 border-t border-looma-hairline pt-5">
        <button type="button" className={btn} onClick={() => void openWeb('account')}>
          Créditos, plan y seguridad
        </button>
        <button type="button" className={btn} onClick={() => void signOut()}>
          Cerrar sesión
        </button>
      </div>
    </div>
  );
}
