import type { Language } from "./i18n";

// Native names remain independent of optional decorative country markers.
const languages: readonly [Language, string, string][] = [
  ["de-DE", "Deutsch", "de"],
  ["en-US", "English (US)", "us"],
  ["es", "Español", "es"],
  ["pt-BR", "Português (Brasil)", "br"],
];

export function createLanguageSelect(current: Language | undefined, label: string, disabled: boolean): HTMLSelectElement {
  const select = document.createElement("select");
  select.id = "language-select";
  select.name = "language";
  select.disabled = disabled;
  select.setAttribute("aria-label", label);

  const rich = CSS.supports("appearance", "base-select") && CSS.supports("selector(::picker(select))");
  if (rich) {
    const button = document.createElement("button");
    button.type = "button";
    button.append(document.createElement("selectedcontent"));
    select.append(button);
  }
  for (const [value, name, country] of languages) {
    const option = document.createElement("option");
    option.value = value;
    option.lang = value;
    option.selected = current === value;
    if (rich) {
      const title = document.createElement("span");
      title.className = "language-option-label";
      title.textContent = name;
      const flag = document.createElement("span");
      flag.className = "language-flag";
      flag.dataset.country = country;
      flag.setAttribute("aria-hidden", "true");
      option.append(title, flag);
    } else {
      option.textContent = name;
    }
    select.append(option);
  }
  return select;
}
