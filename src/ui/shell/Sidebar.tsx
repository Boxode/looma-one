import clsx from 'clsx';
import { APP_VERSION } from '@/config/app';
import { useAccountStore } from '@/store/useAccountStore';
import { Avatar } from '@/ui/account/Avatar';
import { SECTIONS, useShellStore } from '@/store/useShellStore';

export function Sidebar() {
  const section = useShellStore((s) => s.section);
  const go = useShellStore((s) => s.go);
  const user = useAccountStore((s) => s.user);

  return (
    <nav aria-label="Secciones" className="flex w-56 shrink-0 flex-col border-r border-looma-hairline bg-looma-rail">
      <ul className="flex-1 py-3">
        {SECTIONS.map((s, i) => {
          const active = s.id === section;
          return (
            <li key={s.id}>
              <button
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => go(s.id)}
                className={clsx(
                  'flex w-full items-center gap-3 border-l-2 px-4 py-2.5 text-left text-[13px] transition-colors duration-[var(--looma-duration-snap)]',
                  active
                    ? 'border-looma-accent bg-[var(--looma-surface-active)] text-looma-text'
                    : 'border-transparent text-looma-muted-strong hover:bg-[var(--looma-surface-hover)] hover:text-looma-text',
                )}
              >
                <span className="font-mono text-[10px] text-looma-muted">{String(i + 1).padStart(2, '0')}</span>
                {s.label}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="border-t border-looma-hairline px-4 py-3 font-mono text-[10px] tracking-wider text-looma-muted uppercase">
        {user && (
          <p className="mb-2 flex items-center gap-2 normal-case tracking-normal text-looma-muted-strong" title={user.email}>
            <Avatar name={user.name || user.email} url={user.avatarUrl} className="h-6 w-6 shrink-0 text-[10px]" />
            <span className="truncate">{user.name || user.email}</span>
          </p>
        )}
        v{APP_VERSION} · local-first
      </div>
    </nav>
  );
}
