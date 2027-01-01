export type Item = { name: string; price: number; count: number };

export function total(items: Item[]): number {
  return items.reduce((sum, i) => sum + i.price * i.count, 0);
}

export function discounted(items: Item[], percent: number): number {
  if (percent < 0 || percent > 100) {
    throw new Error(`a discount is from 0 to 100, not ${percent}`);
  }
  return Math.round(total(items) * (100 - percent)) / 100;
}

export function byName(items: Item[]): Record<string, number> {
  const counts: Record<string, number> = {};
  for (const item of items) {
    counts[item.name] = (counts[item.name] ?? 0) + item.count;
  }
  return counts;
}
