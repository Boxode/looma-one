/** Proveedores de inicio de sesión de la web de Looma One. */
export type AccountProvider = 'google' | 'github' | 'microsoft';

export interface AccountUserLike {
  email?: string | null;
  user_metadata?: Record<string, unknown> | null;
}

const clean = (v: unknown): string =>
  typeof v === 'string'
    ? // eslint-disable-next-line no-control-regex
      v.replace(/[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069]/g, '').replace(/\s+/g, ' ').trim()
    : '';

/**
 * Nombre que se muestra y se usa como autor de los documentos: el nombre de la cuenta
 * (el mismo `full_name` que se pide al registrarse en la web, o el que da Google/GitHub/Microsoft);
 * si no hay, la parte local del correo.
 */
export function deriveDisplayName(user: AccountUserLike | null | undefined): string {
  if (!user) return '';
  const m = user.user_metadata ?? {};
  for (const key of ['full_name', 'name', 'display_name', 'user_name', 'preferred_username']) {
    const v = clean(m[key]);
    if (v.length >= 2) return v.slice(0, 60);
  }
  const local = clean((user.email ?? '').split('@')[0]);
  return local.slice(0, 60);
}
