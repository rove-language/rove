from dataclasses import dataclass


@dataclass
class Item:
    name: str
    price: float
    count: int


def total(items: list[Item]) -> float:
    return sum(i.price * i.count for i in items)


def discounted(items: list[Item], percent: float) -> float:
    if percent < 0 or percent > 100:
        raise ValueError(f"a discount is from 0 to 100, not {percent}")
    return round(total(items) * (100 - percent) / 100, 2)


def by_name(items: list[Item]) -> dict[str, int]:
    counts: dict[str, int] = {}
    for item in items:
        counts[item.name] = counts.get(item.name, 0) + item.count
    return counts
