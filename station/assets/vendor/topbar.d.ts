// Types for the vendored, untyped topbar.js: only what app.ts uses.
declare const topbar: {
  config(options: { barColors?: Record<number | string, string>; shadowColor?: string }): void;
  show(delayMs?: number): void;
  hide(): void;
};
export default topbar;
