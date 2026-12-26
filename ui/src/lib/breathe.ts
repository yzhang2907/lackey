/**
 * For `onanimationstart`: puts an endless animation on the page's clock instead of its own start, so
 * that everything that breathes does so in step, no matter when it was turned on.
 */
export function inStep(e: AnimationEvent) {
  for (const animation of (e.target as Element).getAnimations({ subtree: true }))
    animation.startTime = 0;
}
