/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,jsx}'],
  theme: {
    extend: {
      colors: {
        // Dark Botanical Liquid Glass Mobile Tokens (AUSHIQ)
        botanical: {
          bg: '#0B3B2B',
          dark: '#123D2A',
          forest: '#16834A',
          glass: '#123D2A',
          emerald: '#16834A',
          lime: '#8BCB55',
          sage: '#DCE9C5',
          ivory: '#F8F6ED',
          muted: '#B6C9AC',
          gold: '#C9A44C',
          water: '#70C9F5',
          sun: '#C9A44C',
        },
        // Desktop Botanical Brand Tokens (AUSHIQ)
        forest: {
          950: '#0B3B2B',
          900: '#123D2A',
          800: '#123D2A',
          700: '#165339',
          600: '#16834A',
          500: '#2E9E5E',
          400: '#8BCB55',
          300: '#A8C2AE',
          200: '#C5DFCA',
          100: '#E9F4EC',
          50: '#F0F7F2',
        },
        cream: {
          50: '#FCFBF6',
          100: '#F8F6ED',
          200: '#EFECE0',
          300: '#E5DFCB',
        },
        ivory: '#F8F6ED',
        charcoal: '#1E2E26',
        muted: '#62756B',
        gold: '#C9A44C',
        mint: {
          soft: '#E8F5EB',
          light: '#EAF8F2',
        },
        sage: '#AFC8B1',
      },
      fontFamily: {
        editorial: ['"Playfair Display"', 'Fraunces', 'Georgia', 'serif'],
        display: ['"Playfair Display"', 'Fraunces', 'Georgia', 'serif'],
        sans: ['Inter', '"Plus Jakarta Sans"', '"Noto Sans Telugu"', '"Noto Sans Devanagari"', 'system-ui', 'sans-serif'],
      },
      boxShadow: {
        botanical: '0 10px 30px -12px rgba(16, 28, 20, 0.25)',
        'glass-1': '0 8px 24px -8px rgba(6, 14, 9, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.16)',
        'glass-2': '0 14px 36px -10px rgba(6, 14, 9, 0.55), inset 0 1px 0 rgba(255, 255, 255, 0.2)',
        'glass-3': '0 22px 50px -12px rgba(4, 10, 6, 0.72), inset 0 1px 1px rgba(255, 255, 255, 0.24)',
        'emerald-glow': '0 0 28px rgba(115, 214, 139, 0.32)',
      },
    },
  },
  plugins: [],
};
