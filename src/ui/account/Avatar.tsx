import clsx from 'clsx';
import { useState } from 'react';

const initials = (name: string) => name.split(/\s+/).filter(Boolean).slice(0, 2).map((p) => p[0]!.toUpperCase()).join('') || '?';

/** Foto de la cuenta; si no hay o no carga, las iniciales. */
export function Avatar({ name, url, className }: { name: string; url: string | null; className?: string }) {
  const [failed, setFailed] = useState(false);
  return url && !failed ? (
    <img src={url} alt="" referrerPolicy="no-referrer" onError={() => setFailed(true)} className={clsx('rounded-full object-cover', className)} />
  ) : (
    <span aria-hidden="true" className={clsx('grid place-items-center rounded-full border border-[var(--looma-hairline-star)] bg-looma-elevated font-serif text-looma-text', className)}>
      {initials(name)}
    </span>
  );
}
