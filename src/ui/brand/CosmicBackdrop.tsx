import clsx from 'clsx';

const STARS: [number, number, number][] = [
  [6, 12, 2], [14, 70, 1.4], [22, 30, 1.6], [31, 88, 1.2], [38, 18, 1.8], [47, 56, 1.2], [55, 8, 1.4], [63, 78, 1.8], [71, 34, 1.2], [79, 92, 1.4], [86, 16, 2], [93, 58, 1.4], [97, 84, 1.2], [11, 46, 1.2], [58, 40, 1],
];

/** Fondo «cósmico» de la firma Looma (igual que el de la web): cuatro nebulosas, rejilla y estrellas. Decorativo. */
export function CosmicBackdrop({ className }: { className?: string }) {
  return (
    <div aria-hidden="true" className={clsx('pointer-events-none absolute inset-0 overflow-hidden bg-[#05070e]', className)}>
      <div
        className="absolute inset-0"
        style={{
          background: [
            'radial-gradient(60% 55% at 18% 28%, rgba(34,211,238,0.2), transparent 68%)',
            'radial-gradient(50% 48% at 84% 20%, rgba(129,140,248,0.2), transparent 68%)',
            'radial-gradient(52% 48% at 72% 84%, rgba(249,115,22,0.14), transparent 70%)',
            'radial-gradient(48% 44% at 24% 82%, rgba(16,185,129,0.13), transparent 70%)',
          ].join(','),
        }}
      />
      <div
        className="looma-drift absolute inset-[-10%] opacity-[0.5]"
        style={{ background: 'radial-gradient(30% 30% at 50% 45%, rgba(255,244,224,0.07), transparent 70%)' }}
      />
      <div
        className="absolute inset-0 opacity-[0.05]"
        style={{
          backgroundImage: 'linear-gradient(to right, rgba(237,239,245,0.75) 1px, transparent 1px), linear-gradient(to bottom, rgba(237,239,245,0.75) 1px, transparent 1px)',
          backgroundSize: '72px 72px',
        }}
      />
      {STARS.map(([x, y, r], i) => (
        <span
          key={i}
          className="absolute rounded-full bg-looma-star"
          style={{ left: `${x}%`, top: `${y}%`, width: r, height: r, opacity: 0.3 + (i % 4) * 0.14, boxShadow: i % 5 === 0 ? '0 0 8px rgba(255,244,224,0.8)' : undefined }}
        />
      ))}
    </div>
  );
}
