import { Logo } from './Logo';
import { isPro } from '../lib/features';

export function Header() {
  const pro = isPro();

  return (
    <header className="fixed top-0 left-0 right-0 z-50 bg-bg-surface/80 backdrop-blur-sm border-b border-border-default">
      <div className="max-w-5xl mx-auto px-4 h-14 flex items-center justify-between">
        {/* Logo + Wordmark */}
        <div className="flex items-center gap-2.5">
          <Logo size={28} />
          <span className="text-lg font-bold tracking-tight">
            <span className="text-accent">Hype</span>
            <span className="text-text-secondary font-normal">My</span>
            <span className="text-text-primary">Bags</span>
          </span>
        </div>

        {/* Right side */}
        <div className="flex items-center gap-2">
          {pro && (
            <span className="text-[10px] font-semibold px-2 py-0.5 rounded-full bg-accent/15 text-accent border border-accent/30">
              PRO
            </span>
          )}
        </div>
      </div>
    </header>
  );
}
