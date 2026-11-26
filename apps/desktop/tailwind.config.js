/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {
      colors: {
        // Encore tokens (src/design-system/encore/encore.css); they resolve inside an .enc screen. Never add hex here.
        enc: Object.fromEntries(
          [
            'stage',
            'ink',
            'ivory',
            'panel',
            'raised',
            'raised-2',
            'text',
            'text-2',
            'text-3',
            'text-4',
            'text-off',
            'line',
            'rule',
          ].map((name) => [name, `var(--enc-${name})`])
        ),
      },
      fontFamily: {
        sans: ['Inter Variable', 'Inter', 'system-ui', 'sans-serif'],
        display: ['Bricolage Grotesque Variable', 'Bricolage Grotesque', 'system-ui', 'sans-serif'],
      },
    },
  },
  plugins: [],
};
