import { create } from 'zustand';
import type { DeepLinkRequest } from '@/services/deeplink/deepLink';

export const SECTIONS = [
  { id: 'home', label: 'Inicio', roadmap: 2, blurb: 'Resumen de la suite: qué está instalado, qué tiene actualización y qué hay de nuevo.' },
  { id: 'apps', label: 'Aplicaciones', roadmap: 3, blurb: 'Instalar, actualizar y quitar Docs, Sheets, Slides y PDF con verificación de integridad.' },
  { id: 'files', label: 'Archivos', roadmap: 7, blurb: 'Documentos recientes de toda la suite y cola de sincronización sin conexión.' },
  { id: 'ai', label: 'IA y MCP', roadmap: 6, blurb: 'Modelos locales según tu equipo, claves propias (BYOK) y servidores MCP compartidos.' },
  { id: 'account', label: 'Cuenta', roadmap: 5, blurb: 'Tu cuenta de Looma, créditos de Studio y sesión compartida con las apps.' },
  { id: 'settings', label: 'Ajustes', roadmap: 8, blurb: 'Idioma, tema, canal de actualizaciones, rutas y diagnóstico.' },
] as const;

export type SectionId = (typeof SECTIONS)[number]['id'];

interface ShellStore {
  section: SectionId;
  /** Petición llegada por `looma://`: solo se muestra; instalar siempre lo confirma la persona (sección 3). */
  request: DeepLinkRequest | null;
  go: (section: SectionId) => void;
  receive: (request: DeepLinkRequest) => void;
  dismissRequest: () => void;
}

export const useShellStore = create<ShellStore>((set) => ({
  section: 'home',
  request: null,
  go: (section) => set({ section }),
  receive: (request) => set({ request, section: request.action === 'install' ? 'apps' : 'home' }),
  dismissRequest: () => set({ request: null }),
}));
