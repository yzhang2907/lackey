// UI strings. The English text is the source text and the lookup key: t("Hold"). The translations are
// in /locales, one file per language, which the backend's messages share.
// Placeholders such as {n} are filled in by t(key, vars).
import zh from "../../../locales/zh.json";
import ja from "../../../locales/ja.json";

export type Key = keyof typeof zh;

export type Lang = "zh" | "en" | "ja";
export const LANGS: readonly Lang[] = ["en", "zh", "ja"];
/** Each language's own name, shown untranslated in the language menu. */
export const LANG_NAMES: Record<Lang, string> = { en: "English", zh: "简体中文", ja: "日本語" };
const TABLES: Record<Lang, Record<string, string>> = { en: {}, zh, ja };

/** Use the saved preference if it is valid, otherwise English (the repository is public and English is its default). */
export function resolveLang(saved: string | null | undefined): Lang {
  return saved === "zh" || saved === "en" || saved === "ja" ? saved : "en";
}

let current: Lang = "en";
/** The page's lang attribute decides whether Han characters are drawn with Chinese or Japanese glyphs. */
const HTML_LANG: Record<Lang, string> = { en: "en", zh: "zh-CN", ja: "ja" };
function use(l: Lang) {
  current = l;
  if (typeof document !== "undefined") document.documentElement.lang = HTML_LANG[l];
}
/** Read the saved language again. The halo window needs this: it stays open while the main window changes the language. */
export function reloadLang() {
  try {
    use(resolveLang(localStorage.getItem("lackey.lang")));
  } catch {
    /* private mode: keep the current language */
  }
}
reloadLang();
export const lang = () => current;
/**
 * Look up the English key in the current language; a missing entry falls back to English. `vars`
 * fill `{name}` placeholders. A key may end in `|context` when one English word needs different
 * translations; the ending is never shown.
 */
export function t(key: string, vars?: Record<string, string | number>): string {
  const text = TABLES[current][key] ?? key.replace(/\|\w+$/, "");
  return vars
    ? text.replace(/\{(\w+)\}/g, (whole, name: string) => String(vars[name] ?? whole))
    : text;
}
const pick = (v: Record<Lang, string>) => v[current];
/** Colon and separators follow the language: full-width in Chinese and Japanese, half-width plus a space in English. */
export const colon = () => pick({ zh: "：", en: ": ", ja: "：" });
export const listSep = () => pick({ zh: "、", en: ", ", ja: "、" });
export const sentenceSep = () => pick({ zh: "；", en: "; ", ja: "。" });
export function setLang(l: Lang) {
  use(l);
  try {
    localStorage.setItem("lackey.lang", l);
  } catch {
    /* ignore */
  }
  if (typeof window !== "undefined") window.dispatchEvent(new Event("lackey-lang"));
}
