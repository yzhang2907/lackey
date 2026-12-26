import { describe, it, expect } from "vitest";
import { slotsFrom, haloFrom, haloProblems, moveSlot, clearSlot } from "../halo";
import type { Halo } from "../keymap";
import { setLang } from "../../lib/i18n";

const kb = (c: number) => ({ keyboard: { _0: [{ type: 2, code: c }] } });

describe("halo editor model", () => {
  it("expands to 8 slots and collapses back to valid options in order", () => {
    const h: Halo = {
      id: "x",
      name: "N",
      options: [
        { label: "a", action: kb(4) },
        { label: "b", action: kb(5) },
      ],
    };
    const slots = slotsFrom(h);
    expect(slots).toHaveLength(8);
    expect(slots[1]).toEqual({ label: "b", action: kb(5) });
    expect(slots[7]).toEqual({ label: "", action: null });
    const moved = moveSlot(slots, 1, 1);
    expect(moved[2]!.label).toBe("b");
    expect(moved[1]!.action).toBeNull();
    expect(haloFrom("x", "N", moved).options.map((o) => o.label)).toEqual(["a", "b"]);
    expect(clearSlot(moved, 0)[0]).toEqual({ label: "", action: null });
    expect(slotsFrom(null).every((s) => s.action === null)).toBe(true);
  });
  it("reports problems in the current language", () => {
    const empty = slotsFrom(null);
    const s = slotsFrom(null);
    s[2] = { label: " ", action: kb(4) };
    s[3] = { label: "x".repeat(81), action: kb(5) };
    const all = () => [...haloProblems("", empty), ...haloProblems("x".repeat(81), s)];
    expect(all()).toEqual([
      "Name is required",
      "At least one slot needs an action",
      "Name must be 80 characters or fewer",
      "Slot 3 has an action but no name",
      "The name of slot 4 must be 80 characters or fewer",
    ]);
    try {
      setLang("zh");
      expect(all()).toEqual([
        "名称不能为空",
        "至少要给一个选项设置动作",
        "名称不能超过 80 字",
        "选项 3 设了动作，但没有名称",
        "选项 4 的名称不能超过 80 字",
      ]);
      setLang("ja");
      expect(all()).toEqual([
        "名前を入力してください",
        "動作を設定した項目が 1 つ以上必要です",
        "名前は 80 文字以内にしてください",
        "項目 3 に名前を付けてください",
        "項目 4 の名前は 80 文字以内にしてください",
      ]);
    } finally {
      setLang("en");
    }
    expect(haloProblems("ok", [{ label: "a", action: kb(4) }, ...empty.slice(1)])).toEqual([]);
  });
});
