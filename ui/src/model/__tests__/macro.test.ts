import { describe, it, expect } from "vitest";
import { stepLabel, macroProblems, moveStep, removeStep, insertStep } from "../macro";
import type { MacroStep } from "../keymap";
import { setLang } from "../../lib/i18n";

const kb: MacroStep = {
  keyboard: {
    _0: [
      { type: 2, code: 0xe0 },
      { type: 2, code: 0x17 },
    ],
  },
};
const ap: MacroStep = {
  application: { _0: { bundleIdentifier: "google-chrome", path: "", name: "Chrome" } },
};
const dl: MacroStep = { delay: { _0: 0.3 } };

describe("macro model", () => {
  it("labels steps", () => {
    setLang("zh");
    expect(stepLabel(kb)).toBe("Ctrl + T");
    expect(stepLabel(ap)).toBe("切换到 Chrome");
    expect(stepLabel(dl)).toBe("等待 0.3 秒");
    setLang("en");
    expect(stepLabel(dl)).toBe("Wait 0.3 s");
    setLang("ja");
    expect(stepLabel(dl)).toBe("0.3 秒待つ");
    setLang("en");
  });
  it("reports problems in the current language", () => {
    const all = () => [
      ...macroProblems("", []),
      ...macroProblems("x".repeat(81), [{ delay: { _0: 0.01 } }]),
      ...macroProblems("m", [kb, { keyboard: { _0: [] } }]),
      ...macroProblems(
        "m",
        Array.from({ length: 33 }, () => dl),
      ),
    ];
    expect(all()).toEqual([
      "Name is required",
      "At least one step is required",
      "Name must be 80 characters or fewer",
      "Step 1: the wait must be 0.05 to 10 s",
      "Step 2 has no keys",
      "A macro can have at most 32 steps",
    ]);
    try {
      setLang("zh");
      expect(all()).toEqual([
        "名称不能为空",
        "至少要有一步",
        "名称不能超过 80 字",
        "第 1 步的等待时间必须在 0.05–10 秒之间",
        "第 2 步没有按键",
        "最多 32 步",
      ]);
      setLang("ja");
      expect(all()).toEqual([
        "名前を入力してください",
        "ステップが 1 つ以上必要です",
        "名前は 80 文字以内にしてください",
        "ステップ 1：待機時間は 0.05–10 秒にしてください",
        "ステップ 2 にキーが設定されていません",
        "ステップは 32 個までです",
      ]);
    } finally {
      setLang("en");
    }
    expect(macroProblems("m", [kb, dl, ap])).toEqual([]);
  });
  it("moves, removes and inserts without mutating", () => {
    const steps = [kb, dl, ap];
    expect(moveStep(steps, 0, 1).map((s) => Object.keys(s)[0])).toEqual([
      "delay",
      "keyboard",
      "application",
    ]);
    expect(moveStep(steps, 0, -1)).toBe(steps);
    expect(removeStep(steps, 1).length).toBe(2);
    expect(insertStep(steps, 1, dl).map((s) => Object.keys(s)[0])).toEqual([
      "keyboard",
      "delay",
      "delay",
      "application",
    ]);
    expect(steps).toHaveLength(3);
  });
});
