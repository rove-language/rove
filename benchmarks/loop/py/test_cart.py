import pytest

from cart import Item, by_name, discounted, total

CART = [Item("tea", 4.5, 2), Item("cup", 12, 1), Item("tea", 4.5, 1)]


def test_total_adds_price_times_count():
    assert total(CART) == 25.5


def test_nothing_costs_nothing():
    assert total([]) == 0


def test_a_discount_comes_off_the_total():
    assert discounted(CART, 10) == 22.95


def test_a_silly_discount_is_refused():
    with pytest.raises(ValueError, match="a discount is from 0 to 100, not 120"):
        discounted(CART, 120)


def test_counts_by_name():
    assert by_name(CART) == {"tea": 3, "cup": 1}
