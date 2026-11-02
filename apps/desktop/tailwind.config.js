/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        aura: {
          bg: "#0B0D14",
          card: "#131722",
          cardHover: "#1A2030",
          border: "#232A40",
          accent: "#8B5CF6",
          accentPink: "#EC4899",
          accentCyan: "#06B6D4",
          gold: "#F59E0B",
          hit: "#10B981",
          miss: "#EF4444",
        },
        // After Hours tokens for new screens: bg-ah-surface, text-ah-ink-soft, border-ah-mic-3 …
        // Values live in src/design-system/tokens.css; never add hex here.
        ah: Object.fromEntries(
          [
            "stage", "surface", "surface-raised", "surface-row", "surface-sunken",
            "line-faint", "line", "line-strong", "track", "key-shadow",
            "ink", "ink-soft", "ink-muted", "ink-disabled",
            "focus", "focus-hover", "on-focus", "gold", "warn",
            "scrim", "lane", "overlay", "overlay-strong", "pause-scrim",
            "mic-1", "mic-2", "mic-3", "mic-4", "mic-5", "mic-6", "mic-7", "mic-8",
          ].map((name) => [name, `var(--${name})`]),
        ),
      },
      spacing: {
        "ah-1": "var(--space-1)", "ah-2": "var(--space-2)", "ah-3": "var(--space-3)", "ah-4": "var(--space-4)",
        "ah-5": "var(--space-5)", "ah-6": "var(--space-6)", "ah-7": "var(--space-7)", "ah-8": "var(--space-8)",
        "ah-safe-x": "var(--safe-x)", "ah-safe-top": "var(--safe-top)", "ah-safe-bottom": "var(--safe-bottom)",
      },
      borderRadius: {
        "ah-xs": "var(--radius-xs)", "ah-sm": "var(--radius-sm)", "ah-md": "var(--radius-md)",
        "ah-lg": "var(--radius-lg)", "ah-xl": "var(--radius-xl)", "ah-pill": "var(--radius-pill)",
      },
      fontFamily: {
        sans: ["Inter", "-apple-system", "BlinkMacSystemFont", "sans-serif"],
        // After Hours (src/design-system/tokens.css)
        "ah-display": "var(--font-display)",
        "ah-sans": "var(--font-sans)",
      },
    },
  },
  plugins: [],
};
