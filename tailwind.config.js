/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        app: {
          bg: "#0F172A",
          sidebar: "#111827",
          surface: "#1E293B",
          primary: "#0D9488",
          secondary: "#14B8A6",
          text: "#F8FAFC",
          muted: "#94A3B8",
        },
      },
    },
  },
  plugins: [],
};
