import catalog from "./locales.json";

export type Language = keyof typeof catalog;
export type TextKey = keyof typeof catalog["en-US"];

let active: Language = "en-US";
export function useLanguage(language: Language): void {
  active = Object.prototype.hasOwnProperty.call(catalog, language) ? language : "en-US";
  document.documentElement.lang = active;
}

export function t(key: TextKey): string {
  return catalog[active][key];
}
