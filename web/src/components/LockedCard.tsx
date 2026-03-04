import { Lock } from 'lucide-react';

interface LockedCardProps {
  title:        string;
  description:  string;
  pro:          boolean;
  onClick?:     () => void;
}

export function LockedCard({ title, description, pro, onClick }: LockedCardProps) {
  return (
    <div
      role={onClick ? 'button' : undefined}
      tabIndex={onClick ? 0 : undefined}
      onClick={onClick}
      onKeyDown={onClick ? (e) => { if (e.key === 'Enter') onClick(); } : undefined}
      className={`bg-bg-card rounded-xl p-3 border border-border-default ${pro ? 'opacity-60' : 'opacity-35'} ${
        onClick ? 'cursor-pointer hover:opacity-50 transition-opacity' : ''
      }`}
    >
      <div className="flex items-center justify-between mb-1">
        <div className="flex items-center gap-1.5">
          <Lock size={10} className="text-text-secondary/50" />
          <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">{title}</h3>
        </div>
        <span className={`text-[10px] font-semibold px-1.5 py-0.5 rounded ${
          pro
            ? 'bg-accent/10 text-accent border border-accent/20'
            : 'bg-bg-surface text-text-secondary/60 border border-border-default'
        }`}>
          {pro ? 'Coming Soon' : 'Pro'}
        </span>
      </div>
      <p className="text-[11px] text-text-secondary/50 leading-relaxed">{description}</p>
    </div>
  );
}
