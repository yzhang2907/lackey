import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

// The production CSP is style-src 'self' / script-src 'self': entry HTML must not contain inline style attributes or inline scripts.
describe("entry HTML respects the strict CSP", () => {
  for (const f of ["index.html", "halo.html"]) {
    it(`${f} has no inline style attributes or inline scripts`, () => {
      const html = readFileSync(resolve(__dirname, "../../..", f), "utf8");
      expect(html).not.toMatch(/\sstyle=/);
      expect(html).not.toMatch(/<script(?![^>]*\ssrc=)[^>]*>[^<]*\S[^<]*<\/script>/);
    });
  }
});
