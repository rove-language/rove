use std::collections::HashMap;

pub struct Item {
    pub name: String,
    pub price: f64,
    pub count: u32,
}

pub fn total(items: &[Item]) -> f64 {
    items.iter().map(|i| i.price * i.count as f64).sum()
}

pub fn discounted(items: &[Item], percent: f64) -> Result<f64, String> {
    if !(0.0..=100.0).contains(&percent) {
        return Err(format!("a discount is from 0 to 100, not {percent}"));
    }
    Ok((total(items) * (100.0 - percent)).round() / 100.0)
}

pub fn by_name(items: &[Item]) -> HashMap<&str, u32> {
    let mut counts = HashMap::new();
    for item in items {
        *counts.entry(item.name.as_str()).or_insert(0) += item.count;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cart() -> Vec<Item> {
        let item = |name: &str, price, count| Item { name: name.into(), price, count };
        vec![item("tea", 4.5, 2), item("cup", 12.0, 1), item("tea", 4.5, 1)]
    }

    #[test]
    fn total_adds_price_times_count() {
        assert_eq!(total(&cart()), 25.5);
    }

    #[test]
    fn nothing_costs_nothing() {
        assert_eq!(total(&[]), 0.0);
    }

    #[test]
    fn a_discount_comes_off_the_total() {
        assert_eq!(discounted(&cart(), 10.0), Ok(22.95));
    }

    #[test]
    fn a_silly_discount_is_refused() {
        assert_eq!(discounted(&cart(), 120.0), Err("a discount is from 0 to 100, not 120".into()));
    }

    #[test]
    fn counts_by_name() {
        assert_eq!(by_name(&cart()), HashMap::from([("tea", 3), ("cup", 1)]));
    }
}
