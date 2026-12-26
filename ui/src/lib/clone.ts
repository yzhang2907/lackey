/** Deep copy of plain JSON data. structuredClone cannot be used: it rejects Svelte's state proxies. */
export const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
