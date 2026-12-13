/* A small C helper that lives next to the Rove program using it.
 * `use c "shapes.h"` finds it here. */
static double circle_area(double r) { return 3.141592653589793 * r * r; }
static int clamp_int(int x, int lo, int hi) { return x < lo ? lo : x > hi ? hi : x; }
static const char *shape_name(int sides) {
    switch (sides) {
    case 3: return "triangle";
    case 4: return "square";
    case 5: return "pentagon";
    default: return 0; /* comes back to Rove as nothing */
    }
}
