package cart

import (
	"fmt"
	"math"
)

type Item struct {
	Name  string
	Price float64
	Count int
}

func Total(items []Item) float64 {
	sum := 0.0
	for _, i := range items {
		sum += i.Price * float64(i.Count)
	}
	return sum
}

func Discounted(items []Item, percent float64) (float64, error) {
	if percent < 0 || percent > 100 {
		return 0, fmt.Errorf("a discount is from 0 to 100, not %v", percent)
	}
	return math.Round(Total(items)*(100-percent)) / 100, nil
}

func ByName(items []Item) map[string]int {
	counts := map[string]int{}
	for _, i := range items {
		counts[i.Name] += i.Count
	}
	return counts
}
