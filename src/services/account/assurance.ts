export interface AalInfo {
  currentLevel: string | null;
  nextLevel: string | null;
}

export interface FactorLike {
  id: string;
  factor_type?: string;
  status?: string;
}

export type Assurance = { needsMfa: false } | { needsMfa: true; factorId: string | null };

/**
 * Una cuenta con verificación en dos pasos solo está «dentro» cuando la sesión llegó al nivel aal2.
 * `factorId` es null si el único factor no es de tipo TOTP (la app solo sabe pedir el código de la app autenticadora).
 */
export function decideAssurance(aal: AalInfo | null | undefined, factors: FactorLike[] | null | undefined): Assurance {
  if (!aal || aal.nextLevel !== 'aal2' || aal.currentLevel === 'aal2') return { needsMfa: false };
  const totp = (factors ?? []).find((f) => f.status === 'verified' && (f.factor_type === undefined || f.factor_type === 'totp'));
  return { needsMfa: true, factorId: totp?.id ?? null };
}

export const isTotpCode = (v: string): boolean => /^\d{6}$/.test(v.trim());
