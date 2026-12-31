#include <math.h>
#include <stdbool.h>

static double sz_corner(double width, double height) { return sqrt(width * width + height * height); }
static const char *sz_words(int steps) { return steps == 1 ? "one step" : steps == 2 ? "two steps" : NULL; }
static bool sz_fits(int size, int room) { return size <= room; }
