const rules = new Intl.PluralRules("en");

/** "1 song", "2 songs". */
export const plural = (n: number, one: string, other = `${one}s`): string =>
  `${n} ${rules.select(n) === "one" ? one : other}`;
