import { describe, it, expect } from "vitest";
import { keyName, actionLabel, storedKeyLabel, CONTROL_NAMES } from "../labels";
import { setLang } from "../../lib/i18n";

describe("labels", () => {
  it("names keys, mouse entries and actions in Chinese", () => {
    setLang("zh");
    expect(CONTROL_NAMES).toHaveLength(6);
    expect(keyName({ type: 2, code: 0x28 })).toBe("Enter");
    expect(keyName({ type: 2, code: 0x04 })).toBe("A");
    expect(keyName({ type: 2, code: 0x68 })).toBe("F13");
    expect(keyName({ type: 7, code: 6 })).toBe("滚轮↓");
    expect(keyName({ type: 9, code: 1 })).toBe("类型 9 0x01");
    expect(
      actionLabel(null, [
        { type: 2, code: 0xe3 },
        { type: 2, code: 0x04 },
      ]),
    ).toBe("Super + A");
    expect(actionLabel(null, [{ type: 2, code: 0 }])).toBe("无");
    expect(actionLabel({ pointerMove: { _0: { dx: 0, dy: 40 } } })).toBe("指针 ↓40");
    expect(actionLabel({ scroll: { _0: { dx: 0, dy: 3 } } })).toBe("滚动 ↓3");
    expect(actionLabel({ scroll: { _0: { dx: -2, dy: 0 } } })).toBe("滚动 ←2");
    expect(actionLabel({ momentaryLayer: { _0: 1 } })).toBe("按住时用第 1 层");
    expect(actionLabel({ toggleLayer: { _0: 2 } })).toBe("开关第 2 层");
    expect(actionLabel({ toLayer: { _0: 0 } })).toBe("切换到第 0 层");
    expect(actionLabel({ oneShotLayer: { _0: 3 } })).toBe("下次按键用第 3 层");
    expect(
      actionLabel({ halo: { _0: "main" } }, null, [{ id: "main", name: "Main menu", options: [] }]),
    ).toBe("光环「Main menu」");
    expect(actionLabel({ futureAction: { _0: 1 } } as any)).toBe("其他动作");
  });
  it("shows a key cleared on the device as None", () => {
    setLang("en");
    expect(storedKeyLabel([[2, 0x01]])).toBe("None");
    expect(storedKeyLabel([[2, 0x04]])).toBe("A");
  });
  it("resolves library references to the item's name", () => {
    setLang("zh");
    const lib = [
      {
        id: "aaaaaaaa-0000-4000-8000-000000000000",
        name: "Chrome",
        slot: 0,
        action: {
          application: { _0: { bundleIdentifier: "google-chrome", path: "", name: "Chrome" } },
        },
      },
      {
        id: "bbbbbbbb-0000-4000-8000-000000000000",
        name: "Open and type",
        slot: 0,
        action: { macro: { _0: [{ delay: { _0: 0.3 } }] } },
      },
    ];
    expect(actionLabel({ library: { _0: lib[0]!.id } }, null, [], lib)).toBe("切换到 Chrome");
    expect(actionLabel({ library: { _0: lib[1]!.id } }, null, [], lib)).toBe("宏「Open and type」");
    expect(
      actionLabel({ library: { _0: "cccccccc-0000-4000-8000-000000000000" } }, null, [], lib),
    ).toBe("动作库 cccccccc");
    setLang("en");
    try {
      expect(actionLabel({ library: { _0: lib[1]!.id } }, null, [], lib)).toBe(
        "Macro “Open and type”",
      );
    } finally {
      setLang("en");
    }
    setLang("ja");
    try {
      expect(actionLabel({ library: { _0: lib[1]!.id } }, null, [], lib)).toBe(
        "マクロ「Open and type」",
      );
      expect(actionLabel({ library: { _0: lib[0]!.id } }, null, [], lib)).toBe("Chrome に切替");
      expect(actionLabel({ macro: { _0: [1, 2] } } as any)).toBe("マクロ（2 ステップ）");
      expect(
        actionLabel({ halo: { _0: "main" } }, null, [
          { id: "main", name: "Main menu", options: [] },
        ]),
      ).toBe("ハロー「Main menu」");
      expect(keyName({ type: 2, code: 0xe0 })).toBe("左 Ctrl");
    } finally {
      setLang("en");
    }
  });
  it("keeps key legends untranslated even when they match a UI string", () => {
    for (const l of ["zh", "en", "ja"] as const) {
      setLang(l);
      expect(keyName({ type: 2, code: 0x4c })).toBe("Delete");
    }
    setLang("en");
  });
  it("speaks English when the UI language is English", () => {
    setLang("en");
    try {
      expect(keyName({ type: 7, code: 6 })).toBe("Wheel down");
      expect(keyName({ type: 2, code: 0xe0 })).toBe("Left Control");
      expect(keyName({ type: 2, code: 0x01 })).toBe("Fn");
      expect(actionLabel(null, [{ type: 2, code: 0 }])).toBe("None");
      expect(actionLabel({ pointerMove: { _0: { dx: 0, dy: 40 } } })).toBe("Pointer ↓40");
      expect(actionLabel({ scroll: { _0: { dx: 0, dy: -5 } } })).toBe("Scroll ↑5");
      expect(
        actionLabel({ halo: { _0: "main" } }, null, [
          { id: "main", name: "Main menu", options: [] },
        ]),
      ).toBe("Halo “Main menu”");
      expect(actionLabel({ macro: { _0: [1, 2] } } as any)).toBe("Macro (2 steps)");
      expect(
        actionLabel({ application: { _0: { name: "Chrome", path: "", bundleIdentifier: "" } } }),
      ).toBe("Switch to Chrome");
      expect(actionLabel({ futureAction: { _0: 1 } } as any)).toBe("Other action");
    } finally {
      setLang("en");
    }
  });
});
