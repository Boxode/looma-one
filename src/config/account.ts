/**
 * Cuenta de Looma (la misma de la web, basada en Supabase Auth).
 * La URL y la clave PÚBLICA (publishable) se inyectan al compilar (VITE_SUPABASE_URL / VITE_SUPABASE_PUBLISHABLE_KEY).
 * Nunca debe ir aquí una clave secreta (service_role): el cliente solo usa la publishable.
 */
export const SUPABASE_URL: string = (import.meta.env.VITE_SUPABASE_URL ?? '').trim();
export const SUPABASE_PUBLISHABLE_KEY: string = (import.meta.env.VITE_SUPABASE_PUBLISHABLE_KEY ?? '').trim();
export const ACCOUNT_CONFIGURED = /^https:\/\/[a-z0-9-]+\.supabase\.co\/?$/i.test(SUPABASE_URL) && SUPABASE_PUBLISHABLE_KEY.length > 20;
