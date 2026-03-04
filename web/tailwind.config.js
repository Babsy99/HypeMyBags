/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        'bg-base': '#0A0A0F',
        'bg-surface': '#12131A',
        'bg-card': '#1A1B25',
        'bg-elevated': '#22232E',
        'border-default': '#2A2B38',
        'text-primary': '#F0F0F5',
        'text-secondary': '#8B8D9E',
        accent: '#F7A825',
        success: '#22C55E',
        danger: '#F43F5E',
        warning: '#F59E0B',
      },
      fontFamily: {
        sans: ['Inter', 'system-ui', '-apple-system', 'sans-serif'],
        mono: ['ui-monospace', 'SFMono-Regular', 'Menlo', 'Monaco', 'Consolas', 'Liberation Mono', 'Courier New', 'monospace'],
      },
      boxShadow: {
        'glow-sm': '0 0 8px 0 #F7A82520',
        'glow-md': '0 0 16px 0 #F7A82530',
      },
    },
  },
  plugins: [],
};
