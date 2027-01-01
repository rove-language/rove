import { expect, test } from "vitest";
import { byName, discounted, total } from "./cart.ts";

const CART = [
  { name: "tea", price: 4.5, count: 2 },
  { name: "cup", price: 12, count: 1 },
  { name: "tea", price: 4.5, count: 1 },
];

test("total adds price times count", () => {
  expect(total(CART)).toBe(25.5);
});

test("nothing costs nothing", () => {
  expect(total([])).toBe(0);
});

test("a discount comes off the total", () => {
  expect(discounted(CART, 10)).toBe(22.95);
});

test("a silly discount is refused", () => {
  expect(() => discounted(CART, 120)).toThrow("a discount is from 0 to 100, not 120");
});

test("counts by name", () => {
  expect(byName(CART)).toEqual({ tea: 3, cup: 1 });
});
