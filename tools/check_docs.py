#!/usr/bin/env python3
"""Checks that the bilingual docs are consistent.

Checks the conventions in AGENTS.md §2:
  1. Every English document has a matching .zh.md
  2. Both versions have the same Markdown structure (heading levels, number of code blocks, table shapes)
  3. The two versions link to each other
  4. All relative links resolve
  5. Optional Japanese versions, .ja.md (currently only the README): structure, values, language links and links agree with the English version

**English is the default** (no language suffix in the file name); Chinese versions add `.zh.md`.

Usage:
    python3 tools/check_docs.py          # run from the repository root
    python3 tools/check_docs.py -v       # also print each document's line counts
"""

import argparse
import collections
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP_DIRS = {".git", "node_modules", ".venv", "__pycache__", "evidence", "superpowers", ".superpowers"}

LINK_RE = re.compile(r"\[([^\]]+)\]\(([^)]+)\)")
H1_RE = re.compile(r"^#\s+(.*)$")
HEAD_RE = re.compile(r"^(#{1,6})\s")
FENCE_RE = re.compile(r"^\s*```")
# Hex literals or runs of hex bytes
HEX_RE = re.compile(r"\b(?:0[xX][0-9a-fA-F]+|[0-9a-fA-F]{2}(?:\s+[0-9a-fA-F]{2})+)\b")
CJK_RE = re.compile(r"[\u4e00-\u9fff]")
INLINE_CODE_RE = re.compile(r"`[^`]*`")
# The language switch line `> 🌐 [<Chinese>](…)` (without `>` in the README) contains Chinese in the English version by design, so it is excluded from the leftover check
LANG_SWITCH_RE = re.compile(r"^\s*(?:>\s*)?🌐.*$", re.M)


def hex_tokens(text):
    """Extract the multiset of hex tokens, to check that a translation did not lose or alter any values."""
    c = collections.Counter()
    for m in HEX_RE.finditer(text):
        c[re.sub(r"\s+", " ", m.group(0)).lower()] += 1
    return c


def collect_docs():
    """Return [(Chinese path, English path)]. English is the default (no suffix); Chinese adds .zh.md."""
    zh = []
    for p in sorted(ROOT.rglob("*.zh.md")):
        if any(part in SKIP_DIRS for part in p.parts):
            continue
        if p.name in ("AGENTS.zh.md", "CLAUDE.zh.md"):
            continue                       # project memory, not part of the docs set
        zh.append(p)
    return [(p, p.with_name(p.name[: -len(".zh.md")] + ".md")) for p in zh]


def find_orphan_zh():
    """Find Chinese documents without a default English version (a sign that the naming convention was not followed)."""
    out = []
    for p in sorted(ROOT.rglob("*.zh.md")):
        if any(part in SKIP_DIRS for part in p.parts):
            continue
        if not p.with_name(p.name[: -len(".zh.md")] + ".md").exists():
            out.append(p)
    return out


def collect_ja():
    """Return [(Japanese path, English path)]. Japanese versions are optional and add .ja.md."""
    out = []
    for p in sorted(ROOT.rglob("*.ja.md")):
        if any(part in SKIP_DIRS for part in p.parts):
            continue
        out.append((p, p.with_name(p.name[: -len(".ja.md")] + ".md")))
    return out


def head_of(text):
    """Roughly the first 900 characters after the H1, used to find the language links."""
    m = H1_RE.search(text)
    return text[:m.end() + 900] if m else text[:900]


def check_ja(ja, en):
    """Check a Japanese version against the English one; return whether it passed."""
    print(f"\n📄 {ja.relative_to(ROOT)}")
    if not en.exists():
        print(f"   ❌ Missing English version {en.name}")
        return False
    ok = True
    jt, et = ja.read_text(encoding="utf-8", errors="ignore"), en.read_text(encoding="utf-8", errors="ignore")
    jp, ep = profile(jt), profile(et)
    diffs = [f"{k} ja={jp[k]} en={ep[k]}" for k in ("heads", "fences", "tables") if jp[k] != ep[k]]
    if diffs:
        for d in diffs:
            print(f"   ❌ Structure differs: {d}")
        ok = False
    else:
        print("   ✅ Structure matches")
    hj, he = hex_tokens(jt), hex_tokens(et)
    if hj != he:
        print(f"   ❌ Values differ: extra in Japanese {dict(hj - he)} / missing in Japanese {dict(he - hj)}")
        ok = False
    else:
        print("   ✅ Values preserved")
    # Links between the three: the Markdown links in each header must point to the other two (only English and Japanese if there is no Chinese version)
    zh = en.with_name(en.name[: -len(".md")] + ".zh.md")
    trio = [f for f in (en, zh, ja) if f.exists()]
    missing = []
    for f in trio:
        head = head_of(f.read_text(encoding="utf-8", errors="ignore"))
        targets = {(f.parent / m.group(2).split("#")[0]).resolve()
                   for m in LINK_RE.finditer(head) if not m.group(2).startswith(("http", "#", "mailto"))}
        for other in trio:
            if other is not f and other.resolve() not in targets:
                missing.append(f"{f.name} header has no link to {other.name}")
    for m in missing:
        print(f"   ❌ {m}")
    if missing:
        ok = False
    else:
        print("   ✅ Language links OK")
    problems = []
    check_links(ja, problems)
    for p in problems:
        print(f"   ❌ {p}")
    if problems:
        ok = False
    else:
        print("   ✅ All relative links valid")
    return ok


def strip_literals(text):
    """Remove fenced code blocks and inline code.

    Chinese inside inline code is a **quote of real program output** (vibekey.py prints Chinese),
    so it may stay; only Chinese left in the prose means something was not translated.
    """
    out, inf = [], False
    for line in text.splitlines():
        if FENCE_RE.match(line):
            inf = not inf
            continue
        if not inf:
            out.append(INLINE_CODE_RE.sub("", line))
    return "\n".join(out)


def profile(text):
    """Extract a structural fingerprint: sequence of heading levels, number of code blocks, table shapes."""
    heads, fences, tables = [], 0, []
    in_fence, cur = False, None
    for line in text.splitlines():
        if FENCE_RE.match(line):
            fences += 1
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        m = HEAD_RE.match(line)
        if m:
            heads.append(len(m.group(1)))
        if line.strip().startswith("|") and line.count("|") >= 2:
            ncol = line.count("|") - 1
            if cur is None:
                cur = ncol
            elif ncol != cur:
                cur = max(cur, ncol)
        else:
            if cur is not None:
                tables.append(cur)
                cur = None
    if cur is not None:
        tables.append(cur)
    return {"heads": heads, "fences": fences, "tables": tables}


def check_links(md, problems):
    for m in LINK_RE.finditer(md.read_text(encoding="utf-8", errors="ignore")):
        target = m.group(2)
        if target.startswith(("http", "#", "mailto")):
            continue
        path = (md.parent / target.split("#")[0]).resolve()
        if not path.exists():
            problems.append(f"Broken link [{m.group(1)}]({target})")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()

    pairs = collect_docs()
    if not pairs:
        print("No documents found")
        return 1

    ok = True

    # 0. No orphaned Chinese versions: the default English version must exist
    orphans = find_orphan_zh()
    if orphans:
        for o in orphans:
            print(f"❌ Orphaned Chinese version (no default English version): {o.relative_to(ROOT)}")
        ok = False

    for zh, en in pairs:
        rel = zh.relative_to(ROOT)
        print(f"\n📄 {rel}")

        # 1. The English version exists
        if not en.exists():
            print(f"   ❌ Missing English version {en.name}")
            ok = False
            continue

        zt, et = zh.read_text(encoding="utf-8", errors="ignore"), en.read_text(encoding="utf-8", errors="ignore")
        zp, ep = profile(zt), profile(et)

        # 2. Same structure
        diffs = []
        if zp["heads"] != ep["heads"]:
            diffs.append(f"heading levels zh={zp['heads']} en={ep['heads']}")
        if zp["fences"] != ep["fences"]:
            diffs.append(f"code blocks zh={zp['fences']} en={ep['fences']}")
        if zp["tables"] != ep["tables"]:
            diffs.append(f"table shapes zh={zp['tables']} en={ep['tables']}")
        if diffs:
            for d in diffs:
                print(f"   ❌ Structure differs: {d}")
            ok = False
        else:
            print(f"   ✅ Structure matches ({len(zp['heads'])} headings / "
                  f"{zp['fences']} code fences / {len(zp['tables'])} tables)")

        # 2.5 Values preserved: hex tokens must match one to one (none lost, none added)
        hz, he = hex_tokens(zt), hex_tokens(et)
        lost, gained = hz - he, he - hz
        if lost or gained:
            if lost:
                print(f"   ❌ {sum(lost.values())} value(s) lost: {dict(lost)}")
            if gained:
                print(f"   ❌ {sum(gained.values())} value(s) added: {dict(gained)}")
            ok = False
        else:
            print(f"   ✅ Values preserved (all {sum(hz.values())} hex tokens match)")

        # 3. Links between versions
        zh_title = H1_RE.search(zt)
        en_title = H1_RE.search(et)
        head_zh = zt[:zh_title.end() + 900] if zh_title else zt[:900]
        head_en = et[:en_title.end() + 900] if en_title else et[:900]
        if en.name not in head_zh:
            print(f"   ❌ Chinese version's header has no link to {en.name}")
            ok = False
        if zh.name not in head_en:
            print(f"   ❌ English version's header has no link to {zh.name}")
            ok = False
        if en.name in head_zh and zh.name in head_en:
            print("   ✅ Chinese and English link to each other")

        # 4. Docs navigation line (required for documents under docs/)
        if zh.parent.name == "docs":
            miss = []
            if "📚" not in head_zh:
                miss.append("Chinese version")
            if "📚" not in head_en:
                miss.append("English version")
            if miss:
                print(f"   ❌ Missing docs navigation line (📚): {', '.join(miss)}")
                ok = False
            else:
                print("   ✅ Docs navigation line OK")

        # 5. Links resolve
        problems = []
        check_links(zh, problems)
        check_links(en, problems)
        if problems:
            for p in problems:
                print(f"   ❌ {p}")
            ok = False
        else:
            print("   ✅ All relative links valid")

        # 6. No Chinese left in the English version's prose
        #    (Chinese in fenced code blocks and inline code is a legitimate quote, and the language switch line does not count either)
        prose = LANG_SWITCH_RE.sub("", strip_literals(et))
        leaked = [l.strip() for l in prose.splitlines() if CJK_RE.search(l)]
        if leaked:
            print(f"   ❌ {len(leaked)} line(s) of Chinese left in the English **prose** (inline code quotes not counted):")
            for l in leaked[:5]:
                print(f"        {l[:88]}")
            if len(leaked) > 5:
                print(f"        …and {len(leaked) - 5} more line(s)")
            ok = False
        else:
            print("   ✅ No Chinese left in the English prose")

        if a.verbose:
            print(f"   ℹ️  Chinese {len(zt.splitlines())} lines / English {len(et.splitlines())} lines")

    for ja, en in collect_ja():
        ok = check_ja(ja, en) and ok

    print()
    print("═" * 60)
    print("✅ All checks passed" if ok else "❌ Problems found, see above")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
