import { beforeEach, describe, expect, it, vi } from 'vitest';
import { decideAssurance, isTotpCode } from '@/services/account/assurance';
import { deriveDisplayName } from '@/services/account/displayName';

describe('decideAssurance (verificación en dos pasos)', () => {
  const totp = { id: 'f1', factor_type: 'totp', status: 'verified' };
  it('sin segundo factor o ya en aal2 no pide nada', () => {
    expect(decideAssurance({ currentLevel: 'aal1', nextLevel: 'aal1' }, [])).toEqual({ needsMfa: false });
    expect(decideAssurance({ currentLevel: 'aal2', nextLevel: 'aal2' }, [totp])).toEqual({ needsMfa: false });
    expect(decideAssurance(null, [totp])).toEqual({ needsMfa: false });
  });
  it('con factor verificado en aal1 exige el código', () => {
    expect(decideAssurance({ currentLevel: 'aal1', nextLevel: 'aal2' }, [totp])).toEqual({ needsMfa: true, factorId: 'f1' });
  });
  it('ignora factores sin verificar o de otro tipo', () => {
    const aal = { currentLevel: 'aal1', nextLevel: 'aal2' };
    expect(decideAssurance(aal, [{ id: 'x', factor_type: 'totp', status: 'unverified' }])).toEqual({ needsMfa: true, factorId: null });
    expect(decideAssurance(aal, [{ id: 'p', factor_type: 'phone', status: 'verified' }])).toEqual({ needsMfa: true, factorId: null });
  });
  it('el código son exactamente 6 dígitos', () => {
    expect(isTotpCode('123456') && isTotpCode(' 123456 ')).toBe(true);
    for (const bad of ['', '12345', '1234567', '12345a', '12 456']) expect(isTotpCode(bad)).toBe(false);
  });
});

describe('deriveDisplayName', () => {
  it('prefiere el nombre de la cuenta y limpia caracteres de control', () => {
    expect(deriveDisplayName({ email: 'a@b.com', user_metadata: { full_name: '  Ana\u202e  Pérez ' } })).toBe('Ana Pérez');
    expect(deriveDisplayName({ email: 'ana@b.com', user_metadata: {} })).toBe('ana');
    expect(deriveDisplayName(null)).toBe('');
  });
});

const svc = vi.hoisted(() => ({
  signInWithPassword: vi.fn(),
  signInWithProvider: vi.fn(),
  cancelProviderSignIn: vi.fn(),
  getAssurance: vi.fn(),
  verifyMfa: vi.fn(),
  currentSession: vi.fn(),
  signOut: vi.fn(),
  getAccountClient: vi.fn(),
  publishIdentity: vi.fn(),
}));
vi.mock('@/config/account', () => ({ ACCOUNT_CONFIGURED: true }));
vi.mock('@/services/account/accountService', async () => ({
  ...svc,
  avatarUrlOf: (await vi.importActual<typeof import('@/services/account/accountService')>('@/services/account/accountService')).avatarUrlOf,
  AccountError: class AccountError extends Error {
    constructor(
      public code: string,
      m: string,
    ) {
      super(m);
    }
  },
}));

import * as account from '@/services/account/accountService';
import { useAccountStore } from '@/store/useAccountStore';

const session = { user: { id: 'u1', email: 'ana@looma.one', app_metadata: { provider: 'google' }, user_metadata: { full_name: 'Ana Pérez', picture: 'https://lh3.googleusercontent.com/a/ana=s96' } } };

describe('useAccountStore', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useAccountStore.setState({ user: null, pendingMfa: null, busy: null, error: null, ready: true });
    svc.currentSession.mockResolvedValue(session);
    svc.getAssurance.mockResolvedValue({ needsMfa: false });
  });

  it('inicia sesión con contraseña y expone el usuario', async () => {
    svc.signInWithPassword.mockResolvedValue(session.user);
    await useAccountStore.getState().signInWithPassword('ana@looma.one', 'x');
    expect(useAccountStore.getState()).toMatchObject({ user: { id: 'u1', name: 'Ana Pérez', provider: 'google' }, busy: null, error: null });
  });

  it('un error muestra el mensaje y no deja sesión', async () => {
    svc.signInWithPassword.mockRejectedValue(new Error('Correo o contraseña incorrectos'));
    await useAccountStore.getState().signInWithPassword('a@b.c', 'mal');
    expect(useAccountStore.getState()).toMatchObject({ user: null, error: 'Correo o contraseña incorrectos', busy: null });
  });

  it('con verificación en dos pasos NO da por iniciada la sesión hasta verificar el código', async () => {
    svc.signInWithPassword.mockResolvedValue(session.user);
    svc.getAssurance.mockResolvedValueOnce({ needsMfa: true, factorId: 'f1' });
    await useAccountStore.getState().signInWithPassword('ana@looma.one', 'x');
    expect(useAccountStore.getState()).toMatchObject({ user: null, pendingMfa: { factorId: 'f1' } });

    svc.verifyMfa.mockResolvedValue(undefined);
    await useAccountStore.getState().verifyMfa('123456');
    expect(svc.verifyMfa).toHaveBeenCalledWith('f1', '123456');
    expect(useAccountStore.getState()).toMatchObject({ user: { id: 'u1' }, pendingMfa: null });
  });

  it('un código incorrecto deja el segundo paso pendiente', async () => {
    useAccountStore.setState({ pendingMfa: { factorId: 'f1' } });
    svc.verifyMfa.mockRejectedValue(new Error('Código incorrecto o vencido.'));
    await useAccountStore.getState().verifyMfa('000000');
    expect(useAccountStore.getState()).toMatchObject({ user: null, pendingMfa: { factorId: 'f1' }, error: 'Código incorrecto o vencido.' });
  });

  it('un factor no TOTP explica que no está soportado sin llamar al servidor', async () => {
    useAccountStore.setState({ pendingMfa: { factorId: null } });
    await useAccountStore.getState().verifyMfa('123456');
    expect(svc.verifyMfa).not.toHaveBeenCalled();
    expect(useAccountStore.getState().error).toContain('no admite');
  });

  it('si no se puede comprobar el nivel de seguridad (sin red) no se da por iniciada', async () => {
    svc.signInWithPassword.mockResolvedValue(session.user);
    svc.getAssurance.mockRejectedValue(new Error('network'));
    await useAccountStore.getState().signInWithPassword('a@b.c', 'x');
    expect(useAccountStore.getState().user).toBeNull();
  });

  it('cancelar el acceso con el navegador no es un error', async () => {
    svc.signInWithProvider.mockRejectedValue(new (account.AccountError as new (c: string, m: string) => Error)('cancelled', 'Inicio de sesión cancelado.'));
    await useAccountStore.getState().signInWithProvider('google');
    expect(useAccountStore.getState()).toMatchObject({ error: null, busy: null, user: null });
  });

  it('cerrar sesión limpia el estado aunque falle la red', async () => {
    useAccountStore.setState({ user: { id: 'u1', email: 'a@b.c', name: 'A', provider: 'email', avatarUrl: null } });
    svc.signOut.mockRejectedValue(new Error('x'));
    await useAccountStore.getState().signOut().catch(() => {});
    expect(useAccountStore.getState().user).toBeNull();
  });

  it('comparte con las apps la identidad (nombre, correo y foto) y no la sesión', async () => {
    svc.signInWithPassword.mockResolvedValue(session.user);
    await useAccountStore.getState().signInWithPassword('ana@looma.one', 'x');
    expect(svc.publishIdentity).toHaveBeenLastCalledWith({ id: 'u1', email: 'ana@looma.one', name: 'Ana Pérez', provider: 'google', avatarUrl: 'https://lh3.googleusercontent.com/a/ana=s96' });
    const sent = JSON.stringify(svc.publishIdentity.mock.calls);
    expect(sent).not.toMatch(/token|password|refresh/i);
  });

  it('deja de compartirla al cerrar sesión y mientras falte el segundo paso', async () => {
    svc.signInWithPassword.mockResolvedValue(session.user);
    svc.getAssurance.mockResolvedValue({ needsMfa: true, factorId: 'f1' });
    await useAccountStore.getState().signInWithPassword('ana@looma.one', 'x');
    expect(svc.publishIdentity).toHaveBeenLastCalledWith(null);
    svc.getAssurance.mockResolvedValue({ needsMfa: false });
    await useAccountStore.getState().signInWithPassword('ana@looma.one', 'x');
    await useAccountStore.getState().signOut();
    expect(svc.publishIdentity).toHaveBeenLastCalledWith(null);
  });

  it('sólo acepta fotos https', () => {
    expect(account.avatarUrlOf({ user_metadata: { avatar_url: 'http://x.com/a.png' } })).toBeNull();
    expect(account.avatarUrlOf({ user_metadata: { avatar_url: 'javascript:alert(1)' } })).toBeNull();
    expect(account.avatarUrlOf({ user_metadata: { picture: 'https://x.com/a.png' } })).toBe('https://x.com/a.png');
  });
});
