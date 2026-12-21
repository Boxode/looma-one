import clsx from 'clsx';

/** Fondo decorativo: luz que se desplaza despacio y unas pocas estrellas. No lleva información. */
const STARS: [number, number, number][] = [
  [12, 18, 1.6], [28, 62, 1.1], [41, 24, 1.4], [57, 80, 1], [66, 14, 1.8], [78, 52, 1.2], [88, 30, 1], [20, 88, 1.3], [92, 78, 1.5], [50, 46, 0.9], [8, 48, 1], [72, 92, 1.1],
];

export function Constellation({ className }: { className?: string }) {
  return (
    <div aria-hidden="true" className={clsx('pointer-events-none absolute inset-0 overflow-hidden', className)}>
      <div className="looma-drift absolute -top-24 -left-20 h-72 w-72 rounded-full opacity-40 blur-3xl" style={{ background: 'radial-gradient(circle, #2f6bff, transparent 70%)' }} />
      <div className="looma-drift absolute -right-16 -bottom-24 h-72 w-72 rounded-full opacity-30 blur-3xl" style={{ background: 'radial-gradient(circle, #22d3ee, transparent 70%)', animationDelay: '-7s' }} />
      <svg className="absolute inset-0 h-full w-full" preserveAspectRatio="none" viewBox="0 0 100 100">
        <polyline points="12,18 41,24 66,14 88,30 78,52 50,46 28,62" fill="none" stroke="var(--looma-accent)" strokeOpacity="0.16" strokeWidth="0.2" vectorEffect="non-scaling-stroke" />
      </svg>
      {STARS.map(([x, y, r], i) => (
        <span key={i} className="absolute rounded-full bg-looma-star" style={{ left: x + '%', top: y + '%', width: r * 1.4, height: r * 1.4, opacity: 0.3 + (i % 4) * 0.12 }} />
      ))}
    </div>
  );
}
