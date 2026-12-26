import { describe, it, expect } from "vitest";
import { platformOf } from "../platform";

describe("platformOf", () => {
  it("recognises the user agents of the three webviews", () => {
    expect(platformOf("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15")).toBe(
      "macos",
    );
    expect(platformOf("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/130.0 Edg/130.0")).toBe(
      "windows",
    );
    expect(platformOf("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15")).toBe("linux");
  });
});
