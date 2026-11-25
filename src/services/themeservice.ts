export type ThemeMode = "light" | "dark" | "system";

const THEME_KEY = "unifyle_theme_preference";
const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");

export function getSavedTheme(): ThemeMode {
  const saved = localStorage.getItem(THEME_KEY);
  if (saved === "light" || saved === "dark" || saved === "system") {
    return saved;
  }
  return "system";
}

export function applyTheme(mode: ThemeMode): void {
  const resolved =
    mode === "system" ? (mediaQuery.matches ? "dark" : "light") : mode;

  document.documentElement.setAttribute("data-theme", resolved);
}

export function setTheme(mode: ThemeMode): void {
  localStorage.setItem(THEME_KEY, mode);
  applyTheme(mode);
}

export function initTheme(): ThemeMode {
  const current = getSavedTheme();
  applyTheme(current);

  mediaQuery.addEventListener("change", () => {
    if (getSavedTheme() === "system") {
      applyTheme("system");
    }
  });

  return current;
}