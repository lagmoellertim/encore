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
      },
      fontFamily: {
        sans: ["Inter", "-apple-system", "BlinkMacSystemFont", "sans-serif"],
      },
    },
  },
  plugins: [],
};
