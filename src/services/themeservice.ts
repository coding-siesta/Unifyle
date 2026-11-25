export type ThemeMode = "light" | "dark" | "system";

const THEME_KEY = "unifyle_theme_preference";
const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
let transitionTimeout: number | undefined;

export function getSavedTheme(): ThemeMode {
  const saved = localStorage.getItem(THEME_KEY);
  if (saved === "light" || saved === "dark" || saved === "system") {
    return saved;
  }
  return "system";
}

export function applyTheme(mode: ThemeMode, animate = false): void {
  const root = document.documentElement;
  const resolved =
    mode === "system" ? (mediaQuery.matches ? "dark" : "light") : mode;

  if (animate) {
    root.classList.add("theme-transition");
    window.clearTimeout(transitionTimeout);
    transitionTimeout = window.setTimeout(() => {
      root.classList.remove("theme-transition");
    }, 300);
  }

  root.setAttribute("data-theme", resolved);
}

export function setTheme(mode: ThemeMode): void {
  localStorage.setItem(THEME_KEY, mode);
  applyTheme(mode, true);
}

export function initTheme(): ThemeMode {
  const current = getSavedTheme();
  applyTheme(current, false);

  mediaQuery.addEventListener("change", () => {
    if (getSavedTheme() === "system") {
      applyTheme("system", true);
    }
  });

  return current;
}