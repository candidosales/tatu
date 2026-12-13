type Forms = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string }

/** `plural(n, { one, few, many, other })`: the form comes from the locale's CLDR rules, so Russian and Arabic get theirs. */
export const plurals = (locale: string) => {
  const rules = new Intl.PluralRules(locale)
  return (n: number, forms: Forms) => `${n} ${forms[rules.select(n)] ?? forms.other}`
}
