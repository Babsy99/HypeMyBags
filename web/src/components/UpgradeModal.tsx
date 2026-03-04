import { useState, type FormEvent } from 'react';
import { X, Check } from 'lucide-react';

const EMAIL_KEY = 'hmb_upgrade_interest';

interface UpgradeModalProps {
  onClose: () => void;
}

function saveEmail(email: string): void {
  try {
    const raw = localStorage.getItem(EMAIL_KEY);
    const list: { email: string; ts: string }[] = raw ? JSON.parse(raw) : [];
    list.push({ email, ts: new Date().toISOString() });
    localStorage.setItem(EMAIL_KEY, JSON.stringify(list));
  } catch {
    // Storage full — silently drop.
  }
}

export function UpgradeModal({ onClose }: UpgradeModalProps) {
  const [email, setEmail] = useState('');
  const [submitted, setSubmitted] = useState(false);

  function handleSubmit(e: FormEvent) {
    e.preventDefault();
    const trimmed = email.trim();
    if (!trimmed) return;
    saveEmail(trimmed);
    setSubmitted(true);
    setTimeout(onClose, 1800);
  }

  return (
    <div
      className="fixed inset-0 z-[100] flex items-center justify-center bg-black/60 px-4"
      onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}
    >
      <div className="relative w-full max-w-sm bg-bg-surface border border-border-default rounded-xl p-5 shadow-2xl">
        {/* Close */}
        <button
          type="button"
          onClick={onClose}
          className="absolute top-3 right-3 text-text-secondary hover:text-text-primary transition-colors"
          aria-label="Close"
        >
          <X size={16} />
        </button>

        {submitted ? (
          /* ── Success state ──────────────────────────────────────────── */
          <div className="flex flex-col items-center py-4 gap-3">
            <div className="w-10 h-10 rounded-full bg-success/15 border border-success/30 flex items-center justify-center">
              <Check size={20} className="text-success" />
            </div>
            <p className="text-sm text-text-primary font-medium">
              You're on the list.
            </p>
            <p className="text-xs text-text-secondary">
              We'll reach out when Pro is available.
            </p>
          </div>
        ) : (
          /* ── Form state ─────────────────────────────────────────────── */
          <>
            <h2 className="text-base font-bold text-text-primary mb-3">
              Unlock Pro Risk Diagnostics
            </h2>

            <ul className="space-y-1.5 mb-4">
              {[
                'Custom stress range',
                'Save and compare trade plans',
                'Export structured risk data',
                'Multi-position view (coming soon)',
              ].map((item) => (
                <li key={item} className="flex items-start gap-2 text-xs text-text-secondary">
                  <span className="text-accent mt-px">&#x2022;</span>
                  {item}
                </li>
              ))}
            </ul>

            <form onSubmit={handleSubmit} className="space-y-3">
              <input
                type="email"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="you@example.com"
                className="w-full bg-bg-card border border-border-default rounded-xl px-3 py-2 text-sm text-text-primary font-mono placeholder-text-secondary/50 focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent/20"
              />
              <button
                type="submit"
                className="w-full bg-accent text-bg-base font-semibold py-2.5 rounded-xl text-sm hover:bg-amber-400 shadow-glow-sm hover:shadow-glow-md transition-all"
              >
                Notify Me
              </button>
            </form>

            <p className="text-[10px] text-text-secondary/40 mt-3 text-center">
              Stored locally. No spam. No third-party sharing.
            </p>
          </>
        )}
      </div>
    </div>
  );
}
