import { createClient, type Session, type SupabaseClient, type User } from '@supabase/supabase-js';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ACCOUNT_CONFIGURED, SUPABASE_PUBLISHABLE_KEY, SUPABASE_URL } from '@/config/account';
import { isTauri } from '@/services/platform/tauri';
import { decideAssurance, isTotpCode, type Assurance } from './assurance';
import type { AccountProvider } from './displayName';

const SUPABASE_PROVIDER: Record<AccountProvider, 'google' | 'github' | 'azure'> = { google: 'google', github: 'github', microsoft: 'azure' };

let client: SupabaseClient | null = null;

/**
 * Cada app guarda SU sesión en el almacenamiento de su propia ventana. No se comparten tokens entre apps:
 * Supabase rota los refresh tokens y reutilizar uno desde otro proceso dispara la revocación por token comprometido.
 */
export function getAccountClient(): SupabaseClient | null {
  if (!ACCOUNT_CONFIGURED) return null;
  if (!client) {
    client = createClient(SUPABASE_URL, SUPABASE_PUBLISHABLE_KEY, {
      auth: { flowType: 'pkce', persistSession: true, autoRefreshToken: true, detectSessionInUrl: false, storageKey: 'looma_one_account_session' },
    });
  }
  return client;
}

export class AccountError extends Error {
  constructor(
    public code: 'not_configured' | 'invalid_credentials' | 'network' | 'cancelled' | 'timeout' | 'desktop_only' | 'invalid_code' | 'mfa_unsupported' | 'failed',
    message: string,
  ) {
    super(message);
  }
}

const need = (): SupabaseClient => {
  const c = getAccountClient();
  if (!c) throw new AccountError('not_configured', 'La cuenta de Looma no está configurada en esta compilación.');
  return c;
};

export async function signInWithPassword(email: string, password: string): Promise<User> {
  const c = need();
  let res;
  try {
    res = await c.auth.signInWithPassword({ email: email.trim(), password });
  } catch {
    throw new AccountError('network', 'No se pudo conectar con Looma. Revisa tu conexión.');
  }
  if (res.error || !res.data.user) {
    const status = (res.error as { status?: number } | null)?.status;
    if (status === 400 || status === 401 || /invalid|credentials/i.test(res.error?.message ?? '')) {
      throw new AccountError('invalid_credentials', 'Correo o contraseña incorrectos (o el correo aún no está confirmado).');
    }
    throw new AccountError('failed', 'No se pudo iniciar sesión. Inténtalo de nuevo.');
  }
  return res.data.user;
}

type OAuthResult = { code: string | null; error: string | null };

/** Inicio de sesión con Google / GitHub / Microsoft mediante el navegador del sistema y un puerto local. */
export async function signInWithProvider(provider: AccountProvider): Promise<User> {
  const c = need();
  if (!isTauri()) throw new AccountError('desktop_only', 'El inicio de sesión con proveedores solo está disponible en la aplicación de escritorio.');

  // Se escucha el evento ANTES de abrir el navegador para no perder una respuesta rápida.
  let resolveCb!: (v: OAuthResult) => void;
  const callback = new Promise<OAuthResult>((r) => (resolveCb = r));
  const unlisten = await listen<OAuthResult>('looma-oauth-callback', (e) => resolveCb(e.payload));
  try {
    const port = await invoke<number>('account_oauth_listen').catch((e) => {
      throw new AccountError('failed', typeof e === 'string' ? e : 'No se pudo iniciar el acceso.');
    });
    const { data, error } = await c.auth.signInWithOAuth({
      provider: SUPABASE_PROVIDER[provider],
      options: { redirectTo: `http://127.0.0.1:${port}/callback`, skipBrowserRedirect: true, ...(provider === 'microsoft' ? { scopes: 'email profile openid' } : {}) },
    });
    if (error || !data?.url) {
      await cancelProviderSignIn();
      throw new AccountError('failed', 'No se pudo iniciar el acceso con ese proveedor.');
    }
    try {
      await invoke('open_external_url', { url: data.url });
    } catch {
      await cancelProviderSignIn();
      throw new AccountError('failed', 'No se pudo abrir el navegador.');
    }
    const cb = await callback;
    if (cb.error === 'timeout') throw new AccountError('timeout', 'Se agotó el tiempo de espera del inicio de sesión.');
    if (cb.error === 'cancelled' || !cb.code) throw new AccountError('cancelled', 'Inicio de sesión cancelado.');
    const ex = await c.auth.exchangeCodeForSession(cb.code);
    if (ex.error || !ex.data.user) throw new AccountError('failed', 'No se pudo completar el inicio de sesión.');
    return ex.data.user;
  } finally {
    unlisten();
  }
}

/** Cierra el puerto local si la persona abandona el inicio de sesión en el navegador. */
export async function cancelProviderSignIn(): Promise<void> {
  if (isTauri()) await invoke('account_oauth_cancel').catch(() => {});
}

/** ¿Esta sesión ya cumple la verificación en dos pasos de la cuenta? */
export async function getAssurance(): Promise<Assurance> {
  const c = need();
  const aal = await c.auth.mfa.getAuthenticatorAssuranceLevel();
  if (aal.error || !aal.data) return { needsMfa: false };
  if (aal.data.nextLevel !== 'aal2' || aal.data.currentLevel === 'aal2') return { needsMfa: false };
  const factors = await c.auth.mfa.listFactors();
  return decideAssurance(aal.data, factors.data?.totp ?? []);
}

export async function verifyMfa(factorId: string, code: string): Promise<void> {
  const c = need();
  if (!isTotpCode(code)) throw new AccountError('invalid_code', 'El código tiene 6 dígitos.');
  const ch = await c.auth.mfa.challenge({ factorId });
  if (ch.error || !ch.data) throw new AccountError('failed', 'No se pudo pedir el código. Inténtalo de nuevo.');
  const v = await c.auth.mfa.verify({ factorId, challengeId: ch.data.id, code: code.trim() });
  if (v.error) throw new AccountError('invalid_code', 'Código incorrecto o vencido.');
}

export async function currentSession(): Promise<Session | null> {
  const { data } = await need().auth.getSession();
  return data.session;
}

export async function signOut(): Promise<void> {
  const c = getAccountClient();
  if (!c) return;
  // «local»: cierra la sesión en este equipo aunque no haya conexión.
  await c.auth.signOut({ scope: 'local' });
}

/** Foto de perfil que da el proveedor de acceso (Google, GitHub…). Sólo se usa si es una dirección https. */
export function avatarUrlOf(u: { user_metadata?: Record<string, unknown> | null } | null | undefined): string | null {
  const m = u?.user_metadata ?? {};
  for (const k of ['avatar_url', 'picture']) {
    const v = m[k];
    if (typeof v === 'string' && v.length <= 500 && v.startsWith('https://')) return v;
  }
  return null;
}

/**
 * Entrega la IDENTIDAD (nombre, correo, foto) a las demás apps de la suite a través del gateway local.
 * Nunca se publican tokens de sesión: cada app no necesita iniciar sesión, pero tampoco recibe la sesión.
 */
export async function publishIdentity(user: { id: string; email: string; name: string; provider: string; avatarUrl: string | null } | null): Promise<void> {
  if (!isTauri()) return;
  try {
    await invoke('account_publish', { profile: user });
  } catch {
    /* compartir la cuenta es un extra: si falla, Looma One sigue funcionando */
  }
}
