export type Platform = "macos" | "windows" | "linux";

export function platformOf(userAgent: string): Platform {
  if (/Macintosh|Mac OS X/.test(userAgent)) return "macos";
  return userAgent.includes("Windows") ? "windows" : "linux";
}
export const platform = (): Platform => platformOf(navigator.userAgent);
