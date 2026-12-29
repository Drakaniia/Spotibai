// The country whose charts Home shows. Defaults to the system locale's region; the user can override it.

const KEY = "spotibai.region";

export const REGIONS = [
  "PH",
  "US",
  "GB",
  "CA",
  "AU",
  "IN",
  "ID",
  "MY",
  "SG",
  "JP",
  "KR",
  "BR",
  "MX",
  "DE",
  "FR",
  "ES",
  "IT",
  "NL",
] as const;

const names = new Intl.DisplayNames(["en"], { type: "region" });

/** ISO code, or "ZZ" for worldwide. */
function detect(): string {
  const saved =
    typeof localStorage === "undefined" ? null : localStorage.getItem(KEY);
  if (saved === "ZZ" || (saved && saved.length === 2)) return saved;
  const region =
    typeof navigator === "undefined"
      ? undefined
      : new Intl.Locale(navigator.language).region;
  return region && region.length === 2 ? region : "ZZ";
}

class RegionStore {
  code = $state(detect());
  get name() {
    return this.code === "ZZ"
      ? "the world"
      : (names.of(this.code) ?? this.code);
  }
  set(code: string) {
    this.code = code;
    localStorage.setItem(KEY, code);
  }
}

export const region = new RegionStore();
export const regionName = (code: string) => names.of(code) ?? code;
