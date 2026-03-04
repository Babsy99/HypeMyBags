interface LogoProps {
  size?: number;
  className?: string;
}

/**
 * HypeMyBags logo — stylized "H" with upward-trending diagonal.
 * Merges the "H" letterform with a chart-going-up motif.
 */
export function Logo({ size = 24, className = '' }: LogoProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
    >
      <defs>
        <linearGradient id="hmb-grad" x1="0" y1="32" x2="32" y2="0">
          <stop offset="0%" stopColor="#F59E0B" />
          <stop offset="100%" stopColor="#F7A825" />
        </linearGradient>
      </defs>
      {/* Left vertical bar of H */}
      <rect x="4" y="6" width="3.5" height="20" rx="1.5" fill="url(#hmb-grad)" />
      {/* Right vertical bar of H */}
      <rect x="24.5" y="6" width="3.5" height="20" rx="1.5" fill="url(#hmb-grad)" />
      {/* Diagonal crossbar — trending upward from left to right */}
      <rect
        x="6"
        y="14"
        width="22"
        height="3"
        rx="1.5"
        fill="url(#hmb-grad)"
        transform="rotate(-12 16 16)"
      />
      {/* Upward arrow tip */}
      <path
        d="M25 8 L28 12 L22 12 Z"
        fill="url(#hmb-grad)"
      />
    </svg>
  );
}
