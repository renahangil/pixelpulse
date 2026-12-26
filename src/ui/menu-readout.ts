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
  island.querySelector("[data-menu-readout]")?.remove();
  island.append(target);
  target.addEventListener("blur", () => target.remove(), { once: true });
  target.focus({ preventScroll: true });
  if (document.activeElement === target) return true;
  target.remove();
  return false;
}
