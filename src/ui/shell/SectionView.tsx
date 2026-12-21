import { SECTIONS, type SectionId } from '@/store/useShellStore';

/** Marcador de cada sección hasta que se construya (el número es la sección del plan de construcción). */
export function SectionView({ id }: { id: SectionId }) {
  const s = SECTIONS.find((x) => x.id === id)!;
  return (
    <section className="mx-auto max-w-2xl px-10 py-14">
      <p className="font-mono text-[11px] tracking-[0.16em] text-looma-muted uppercase">Looma One · {s.label}</p>
      <h1 className="mt-3 font-serif text-4xl text-looma-text">{s.label}</h1>
      <p className="mt-4 text-[15px] leading-relaxed text-looma-muted-strong">{s.blurb}</p>
      <div className="mt-8 inline-block border border-looma-hairline-strong px-3 py-1.5 font-mono text-[11px] tracking-wider text-looma-muted uppercase">
        Pendiente · sección {s.roadmap} del plan
      </div>
    </section>
  );
}
