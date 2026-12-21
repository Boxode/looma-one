import { describe, expect, it } from 'vitest';
import { parseDeepLinkPayload } from '@/services/deeplink/deepLink';
import { useShellStore } from '@/store/useShellStore';

describe('parseDeepLinkPayload', () => {
  it('acepta open e install de apps conocidas', () => {
    expect(parseDeepLinkPayload({ action: 'open' })).toEqual({ action: 'open' });
    expect(parseDeepLinkPayload({ action: 'install', appId: 'looma-docs' })).toEqual({ action: 'install', appId: 'looma-docs' });
  });

  it('rechaza todo lo demás', () => {
    for (const bad of [null, undefined, 1, 'open', {}, { action: 'install' }, { action: 'install', appId: 'evil' }, { action: 'install', appId: '../x' }, { action: 'run', appId: 'looma-docs' }]) {
      expect(parseDeepLinkPayload(bad)).toBeNull();
    }
  });
});

describe('useShellStore', () => {
  it('una petición de instalar lleva a Aplicaciones y se puede descartar', () => {
    useShellStore.getState().receive({ action: 'install', appId: 'looma-pdf' });
    expect(useShellStore.getState().section).toBe('apps');
    expect(useShellStore.getState().request).toEqual({ action: 'install', appId: 'looma-pdf' });
    useShellStore.getState().dismissRequest();
    expect(useShellStore.getState().request).toBeNull();
  });
});
