import { create } from 'zustand';
import type { Session, User } from '@supabase/supabase-js';
import { ACCOUNT_CONFIGURED } from '@/config/account';
import * as account from '@/services/account/accountService';
import { deriveDisplayName, type AccountProvider } from '@/services/account/displayName';

export interface AccountUser {
  id: string;
  email: string;
  name: string;
  provider: string;
  /** Foto del proveedor de acceso (https) o null. */
  avatarUrl: string | null;
}

export function toAccountUser(u: User | null): AccountUser | null {
  if (!u) return null;
  const provider = String((u.app_metadata as Record<string, unknown> | undefined)?.provider ?? 'email');
  return { id: u.id, email: u.email ?? '', name: deriveDisplayName(u), provider, avatarUrl: account.avatarUrlOf(u) };
}

interface AccountStore {
  configured: boolean;
  ready: boolean;
  /** Solo hay usuario cuando la sesión cumple la verificación en dos pasos (si la cuenta la tiene). */
  user: AccountUser | null;
  /** Sesión iniciada pero falta el código de la app autenticadora. `factorId` null: el factor no es TOTP. */
  pendingMfa: { factorId: string | null } | null;
  busy: AccountProvider | 'password' | 'mfa' | null;
  error: string | null;
  init: () => Promise<void>;
  signInWithPassword: (email: string, password: string) => Promise<void>;
  signInWithProvider: (provider: AccountProvider) => Promise<void>;
  cancelProvider: () => Promise<void>;
  verifyMfa: (code: string) => Promise<void>;
  signOut: () => Promise<void>;
  clearError: () => void;
}

let initialized = false;
const message = (e: unknown, fallback: string) => (e instanceof Error && e.message ? e.message : fallback);

export const useAccountStore = create<AccountStore>((set, get) => {
  /** Decide si la sesión da acceso o todavía exige el segundo paso. */
  async function settle(session: Session | null) {
    if (!session) {
      void account.publishIdentity(null);
      return set({ user: null, pendingMfa: null, ready: true });
    }
    try {
      const a = await account.getAssurance();
      if (a.needsMfa) {
        void account.publishIdentity(null);
        set({ user: null, pendingMfa: { factorId: a.factorId }, ready: true });
      } else {
        const user = toAccountUser(session.user);
        void account.publishIdentity(user);
        set({ user, pendingMfa: null, ready: true });
      }
    } catch {
      // Sin red no se puede comprobar el nivel: por seguridad no se da por iniciada la sesión.
      void account.publishIdentity(null);
      set({ user: null, pendingMfa: null, ready: true });
    }
  }

  return {
    configured: ACCOUNT_CONFIGURED,
    ready: !ACCOUNT_CONFIGURED,
    user: null,
    pendingMfa: null,
    busy: null,
    error: null,
    clearError: () => set({ error: null }),

    init: async () => {
      if (initialized || !ACCOUNT_CONFIGURED) return;
      initialized = true;
      const client = account.getAccountClient();
      if (!client) return;
      try {
        await settle(await account.currentSession());
      } catch {
        set({ ready: true });
      }
      // Sin llamar a Supabase dentro del propio callback (puede bloquearse): se difiere un turno.
      client.auth.onAuthStateChange((_event, session) => {
        setTimeout(() => void settle(session), 0);
      });
    },

    signInWithPassword: async (email, password) => {
      set({ busy: 'password', error: null });
      try {
        await account.signInWithPassword(email, password);
        await settle(await account.currentSession());
        set({ busy: null });
      } catch (e) {
        set({ busy: null, error: message(e, 'No se pudo iniciar sesión.') });
      }
    },

    signInWithProvider: async (provider) => {
      set({ busy: provider, error: null });
      try {
        await account.signInWithProvider(provider);
        await settle(await account.currentSession());
        set({ busy: null });
      } catch (e) {
        const cancelled = e instanceof account.AccountError && e.code === 'cancelled';
        set({ busy: null, error: cancelled ? null : message(e, 'No se pudo iniciar sesión.') });
      }
    },

    cancelProvider: async () => {
      await account.cancelProviderSignIn();
    },

    verifyMfa: async (code) => {
      const pending = get().pendingMfa;
      if (!pending) return;
      if (!pending.factorId) return set({ error: 'Esta cuenta usa un método de verificación que la app aún no admite. Gestiona tu cuenta en la web.' });
      set({ busy: 'mfa', error: null });
      try {
        await account.verifyMfa(pending.factorId, code);
        await settle(await account.currentSession());
        set({ busy: null });
      } catch (e) {
        set({ busy: null, error: message(e, 'No se pudo verificar el código.') });
      }
    },

    signOut: async () => {
      try {
        await account.signOut();
      } catch {
        /* sin red: igualmente se olvida la sesión en este equipo */
      } finally {
        void account.publishIdentity(null);
        set({ user: null, pendingMfa: null, error: null, busy: null });
      }
    },
  };
});
