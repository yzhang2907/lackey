import { describe, it, expect } from "vitest";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import ZH from "../../../../locales/zh.json";
import JA from "../../../../locales/ja.json";
import { t, colon, setLang, resolveLang } from "../i18n";

const SRC = join(__dirname, "../..");
const HAN = /\p{Script=Han}/u;
function walk(dir: string, out: string[] = []): string[] {
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}
const files = walk(SRC)
  .filter((f) => /\.(ts|svelte|css|html)$/.test(f))
  .map((f) => ({ name: relative(SRC, f).replaceAll("\\", "/"), text: readFileSync(f, "utf8") }));
/** The backend's messages, written as tr!("..."), share the locale files. */
const rust = ["apps", "crates"]
  .flatMap((dir) => walk(join(SRC, "../..", dir)))
  .filter((f) => f.endsWith(".rs"))
  .map((f) => readFileSync(f, "utf8"));
const sources = files.filter((f) => !f.name.includes("__tests__"));

/** Tests that check the Chinese and Japanese localization itself. */
const LOCALIZATION_TESTS = [
  "lib/__tests__/i18n.test.ts",
  "model/__tests__/draft.test.ts",
  "model/__tests__/halo.test.ts",
  "model/__tests__/labels.test.ts",
  "model/__tests__/macro.test.ts",
];

describe("i18n", () => {
  // Keys passed through a variable are typed as Key, so svelte-check covers those.
  it('has Chinese and Japanese entries for every t("…") literal in the sources', () => {
    const keys = new Set<string>();
    for (const { text } of sources)
      for (const m of text.matchAll(/\bt\(("(?:[^"\\]|\\.)*")\s*[,)]/g))
        keys.add(JSON.parse(m[1]!));
    expect(keys.size).toBeGreaterThan(100);
    expect([...keys].filter((k) => !(k in ZH) || !(k in JA))).toEqual([]);
  });
  it("has the same keys in both tables, no empty text, and the same placeholders everywhere", () => {
    expect(Object.keys(JA).sort()).toEqual(Object.keys(ZH).sort());
    const placeholders = (s: string) => (s.match(/\{[^}]*\}/g) ?? []).sort();
    for (const table of [ZH, JA])
      for (const [k, v] of Object.entries(table)) {
        expect(v, k).not.toBe("");
        expect(placeholders(v), k).toEqual(placeholders(k));
      }
  });
  it("has no entries that the sources do not use", () => {
    const code = sources
      .filter((f) => f.name !== "lib/i18n.ts")
      .map((f) => f.text)
      .concat(rust)
      .join();
    expect(Object.keys(ZH).filter((k) => !code.includes(JSON.stringify(k)))).toEqual([]);
  });
  it("translates, and falls back to the English key", () => {
    try {
      setLang("en");
      expect(t("Keymap")).toBe("Keymap");
      expect(t("No such entry")).toBe("No such entry");
      setLang("zh");
      expect(t("Keymap")).toBe("键位");
      expect(t("No such entry")).toBe("No such entry");
      setLang("ja");
      expect(t("Keymap")).toBe("キーマップ");
      expect(t("Settings")).toBe("設定");
      expect(t("No such entry")).toBe("No such entry");
    } finally {
      setLang("en");
    }
  });
  it("tells apart the meanings of one English word, without showing the context", () => {
    try {
      setLang("en");
      expect(t("Press|light")).toBe("Press");
      setLang("zh");
      expect(t("Press")).toBe("单击");
      expect(t("Press|light")).toBe("按下");
    } finally {
      setLang("en");
    }
  });
  it("fills placeholders, leaving braces and dollar signs in values alone", () => {
    try {
      setLang("en");
      expect(t("Halo “{name}” slot {n}", { name: "{n} $&", n: 2 })).toBe("Halo “{n} $&” slot 2");
      expect(colon()).toBe(": ");
      setLang("zh");
      expect(t("Macro ({n} steps)", { n: 2 })).toBe("宏（2 步）");
      expect(colon()).toBe("：");
      setLang("ja");
      expect(t("Switch to {name}", { name: "Chrome" })).toBe("Chrome に切替");
    } finally {
      setLang("en");
    }
  });
  it("defaults to English unless a valid preference was saved", () => {
    expect(resolveLang(null)).toBe("en");
    expect(resolveLang("")).toBe("en");
    expect(resolveLang("fr")).toBe("en");
    expect(resolveLang("zh")).toBe("zh");
    expect(resolveLang("ja")).toBe("ja");
  });
  it("has no Han characters outside the i18n tables and the localization tests", () => {
    const allowed = new Set(["lib/i18n.ts", ...LOCALIZATION_TESTS]);
    const offenders = files
      .filter((f) => !allowed.has(f.name))
      .flatMap((f) =>
        f.text
          .split("\n")
          .filter((l) => HAN.test(l))
          .map((l) => `${f.name}: ${l.trim()}`),
      );
    expect(offenders).toEqual([]);
  });
});
