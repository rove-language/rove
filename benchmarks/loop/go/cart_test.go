package cart

import (
	"maps"
	"testing"
)

var items = []Item{{"tea", 4.5, 2}, {"cup", 12, 1}, {"tea", 4.5, 1}}

func TestTotalAddsPriceTimesCount(t *testing.T) {
	if got := Total(items); got != 25.5 {
		t.Errorf("Total = %v, want 25.5", got)
	}
}

func TestNothingCostsNothing(t *testing.T) {
	if got := Total(nil); got != 0 {
		t.Errorf("Total = %v, want 0", got)
	}
}

func TestADiscountComesOffTheTotal(t *testing.T) {
	got, err := Discounted(items, 10)
	if err != nil || got != 22.95 {
		t.Errorf("Discounted = %v, %v, want 22.95", got, err)
	}
}

func TestASillyDiscountIsRefused(t *testing.T) {
	_, err := Discounted(items, 120)
	if err == nil || err.Error() != "a discount is from 0 to 100, not 120" {
		t.Errorf("err = %v", err)
	}
}

func TestCountsByName(t *testing.T) {
	if got := ByName(items); !maps.Equal(got, map[string]int{"tea": 3, "cup": 1}) {
		t.Errorf("ByName = %v", got)
	}
}
