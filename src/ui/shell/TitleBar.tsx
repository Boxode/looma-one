import { windowControls } from '@/services/platform/tauri';

const btn =
  'h-8 w-11 grid place-items-center text-looma-muted hover:text-looma-text hover:bg-[var(--looma-surface-hover)] transition-colors duration-[var(--looma-duration-snap)]';

export function TitleBar() {
  return (
    <header
      data-tauri-drag-region
      className="flex h-8 shrink-0 items-center justify-between border-b border-looma-hairline bg-looma-chrome pl-3 select-none"
      onDoubleClick={() => void windowControls.toggleMaximize()}
    >
      <div data-tauri-drag-region className="flex items-center gap-2 font-mono text-[11px] tracking-[0.14em] text-looma-muted-strong uppercase">
        <img src="/looma-one-logo.svg" alt="" width={14} height={14} draggable={false} />
        Looma One
      </div>
      <div className="flex">
        <button type="button" aria-label="Minimizar" className={btn} onClick={() => void windowControls.minimize()}>
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5h10" stroke="currentColor" /></svg>
        </button>
        <button type="button" aria-label="Maximizar o restaurar" className={btn} onClick={() => void windowControls.toggleMaximize()}>
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>
        </button>
        <button
          type="button"
          aria-label="Cerrar"
          className={`${btn} hover:!bg-looma-rose hover:!text-white`}
          onClick={() => void windowControls.close()}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg>
        </button>
      </div>
    </header>
  );
}
