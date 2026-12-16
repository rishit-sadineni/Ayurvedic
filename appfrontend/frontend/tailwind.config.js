/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,jsx}'],
  theme: {
    extend: {
      colors: {
        // Dark Botanical Liquid Glass Mobile Tokens
        botanical: {
          bg: '#0E1F15',
          dark: '#183D28',
          forest: '#247A42',
          glass: '#1E4C31',
          emerald: '#247A42',
          lime: '#B5F43B',
          sage: '#DCE9C5',
          ivory: '#F5F2DF',
          muted: '#B6C9AC',
          gold: '#F5C94E',
          water: '#70C9F5',
          sun: '#F5C94E',
        },
        // Preserved Desktop Botanical Luxury Tokens
        forest: {
          950: '#101C14',
          900: '#14251B',
          800: '#1B3425',
          700: '#244331',
          600: '#397A5B',
          500: '#52B788',
          400: '#73D68B',
          300: '#AFC8B1',
          200: '#B7E4C7',
          100: '#E8F5EB',
          50: '#EAF8F2',
        },
        cream: {
          50: '#FCFBF8',
          100: '#F7F5ED',
          200: '#EFECE0',
          300: '#E7DEC9',
        },
        ivory: '#F5F7F0',
        charcoal: '#26332D',
        muted: '#77877C',
        gold: '#C6AA70',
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
