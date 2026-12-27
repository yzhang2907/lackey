// Ring-sector geometry: N equal wedges, wedge 0 centred on 12 o'clock, clockwise. SVG coordinates, y down.
const polar = (r: number, angle: number, cx: number, cy: number) => ({
  x: cx + r * Math.sin(angle),
  y: cy - r * Math.cos(angle),
});
const fmt = (v: number) => (Math.abs(v) < 1e-9 ? 0 : Math.round(v * 1000) / 1000);

/** Centre point of wedge i (at radius r), used to place the label. */
export function wedgeCenter(n: number, i: number, r: number, cx = 0, cy = 0) {
  const a = (i * 2 * Math.PI) / Math.max(n, 1);
  const p = polar(r, a, cx, cy);
  return { x: fmt(p.x), y: fmt(p.y) };
}

/**
 * SVG path of wedge i (outer radius `outer`, inner radius `inner`); a single option draws the whole ring.
 * `inset` moves every edge inwards by that distance: with a round stroke of the same colour, the
 * wedge gets rounded corners.
 */
export function wedgePath(
  n: number,
  i: number,
  outer: number,
  inner: number,
  cx = 0,
  cy = 0,
  inset = 0,
): string {
  outer -= inset;
  inner += inset;
  if (n <= 1) {
    // Whole ring: two half circles joined (outer clockwise, inner counter-clockwise); evenodd fill leaves the centre hole.
    const o1 = polar(outer, 0, cx, cy),
      o2 = polar(outer, Math.PI, cx, cy);
    const i1 = polar(inner, 0, cx, cy),
      i2 = polar(inner, Math.PI, cx, cy);
    return (
      `M ${fmt(o1.x)} ${fmt(o1.y)} A ${outer} ${outer} 0 1 1 ${fmt(o2.x)} ${fmt(o2.y)} A ${outer} ${outer} 0 1 1 ${fmt(o1.x)} ${fmt(o1.y)} ` +
      `M ${fmt(i1.x)} ${fmt(i1.y)} A ${inner} ${inner} 0 1 0 ${fmt(i2.x)} ${fmt(i2.y)} A ${inner} ${inner} 0 1 0 ${fmt(i1.x)} ${fmt(i1.y)} Z`
    );
  }
  const step = (2 * Math.PI) / n;
  const start = i * step - step / 2,
    end = start + step;
  // The angle that moves a side by `inset`; it is larger closer to the centre.
  const outerGap = Math.asin(inset / outer),
    innerGap = Math.asin(inset / inner);
  const o1 = polar(outer, start + outerGap, cx, cy),
    o2 = polar(outer, end - outerGap, cx, cy);
  const i1 = polar(inner, end - innerGap, cx, cy),
    i2 = polar(inner, start + innerGap, cx, cy);
  return `M ${fmt(o1.x)} ${fmt(o1.y)} A ${outer} ${outer} 0 0 1 ${fmt(o2.x)} ${fmt(o2.y)} L ${fmt(i1.x)} ${fmt(i1.y)} A ${inner} ${inner} 0 0 0 ${fmt(i2.x)} ${fmt(i2.y)} Z`;
}

/** The step count nearest to `from` that points at option `selected` of n, so a dial turns the short way round. */
export function nearestTurn(from: number, selected: number, n: number): number {
  return selected + n * Math.round((from - selected) / Math.max(n, 1));
}
