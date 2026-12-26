// A menu selection is an explicit request. A focused semantic target offers
// the cached text to assistive technology without relying on a live-region event
// across the native popup's focus transition. No extra sequential tab stop.
export function focusMenuReadout(island: HTMLElement, label: string): boolean {
  const target = document.createElement("div");
  target.className = "sr-only";
  target.dataset.menuReadout = "";
  target.setAttribute("role", "group");
  target.setAttribute("aria-label", label);
  target.tabIndex = -1;
  const previous = island.querySelector("[data-menu-readout]");
  island.append(target);
  target.addEventListener("blur", () => target.remove(), { once: true });
  target.focus({ preventScroll: true });
  if (document.activeElement === target) {
    // Moving focus first allows the previous target to remove itself on blur.
    // Removing a focused node directly can re-enter its blur handler.
    previous?.remove();
    return true;
  }
  target.remove();
  return false;
}
