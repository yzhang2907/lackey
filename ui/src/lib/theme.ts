// Appearance: dark (default) / light / follow the system. Only a local preference, kept in localStorage like the language.
export type Theme = "dark" | "light" | "system";

export function resolveTheme(saved: string | null | undefined): Theme {
  return saved === "dark" || saved === "light" || saved === "system" ? saved : "dark";
}

let media: MediaQueryList | null = null;
const syncSystem = () => {
  const root = document.documentElement;
  root.classList.toggle("light-system", root.dataset.theme === "system" && !!media?.matches);
};

/** Writes the choice to <html data-theme>; for "system", also adds .light-system according to the system's scheme (app.css uses it to pick the light tokens). */
export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  root.dataset.theme = theme;
  if (!media && typeof window !== "undefined" && typeof window.matchMedia === "function") {
    media = window.matchMedia("(prefers-color-scheme: light)");
    media.addEventListener("change", syncSystem);
  }
  syncSystem();
}

export function getTheme(): Theme {
  try {
    return resolveTheme(localStorage.getItem("lackey.theme"));
  } catch {
    return "dark";
  }
}

export function setTheme(theme: Theme) {
  try {
    localStorage.setItem("lackey.theme", theme);
  } catch {
    /* ignore */
  }
  applyTheme(theme);
}
