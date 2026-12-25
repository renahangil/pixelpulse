import { t } from "./i18n";
import type { Snapshot } from "./metrics";

export type Palette = "default" | "high-contrast-dark" | "high-contrast-light" | "color-vision";
export interface Accessibility {
  palette: Palette;
  readable_font: boolean;
  larger_text: boolean;
  reduced_motion: boolean;
  announcements: boolean;
}

export function applyAccessibility(value: Accessibility): void {
  const root = document.documentElement;
  root.dataset.palette = value.palette;
  root.toggleAttribute("data-readable-font", value.readable_font);
  root.toggleAttribute("data-larger-text", value.larger_text);
  root.toggleAttribute("data-reduced-motion", value.reduced_motion);
}

// A single cached snapshot, never a second hardware collector or speech service.
export function metricSummary(snapshot: Snapshot | null): string[] {
  const format = (value: number | null | undefined): string =>
    value == null || !Number.isFinite(value) || value < 0 || value > 100
      ? t("na") : new Intl.NumberFormat(document.documentElement.lang, { style: "percent", maximumFractionDigits: 0 }).format(value / 100);
  if (!snapshot) return [t("noSnapshot")];
  return [
    `${t("metricCpu")}: ${format(snapshot.cpu_percent)}`,
    `${t("metricRam")}: ${format(snapshot.ram_percent)}`,
    `${t(snapshot.gpu?.integrated === true ? "metricIntegratedGpu" : "metricGpu")}: ${format(snapshot.gpu?.usage_percent)}`,
    `${t("metricStorage")} ${snapshot.system_volume?.replace(/[\\:]/g, "") || ""}: ${format(snapshot.disk?.used_percent)}`,
    ...snapshot.volumes.map(volume => `${t("metricStorage")} ${volume.letter.replace(/[\\:]/g, "")}: ${format(volume.usage?.used_percent)}`),
  ];
}
