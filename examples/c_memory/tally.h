/* A C library that hands out memory, as most of them do: every tally_new
   needs a tally_free. main.rv lets Rove make that call. */
#include <stdlib.h>

typedef struct {
    double total;
    double *numbers; /* room for a million, so forgetting to free would show */
} Tally;

#define TALLY_BYTES ((long long)(1000000 * sizeof(double)))
static long tallies_alive;

static Tally *tally_new(void) {
    Tally *tally = malloc(sizeof(Tally));
    double *numbers = malloc((size_t)TALLY_BYTES);
    if (!tally || !numbers) abort();
    *tally = (Tally){0, numbers};
    tallies_alive++;
    rove_memory(TALLY_BYTES); /* so Rove knows there's a lot behind this pointer */
    return tally;
}

static void tally_add(Tally *tally, double number) { tally->total += number; }
static double tally_total(Tally *tally) { return tally->total; }
static long tally_count(void) { return tallies_alive; }

static void tally_free(Tally *tally) {
    free(tally->numbers);
    free(tally);
    tallies_alive--;
    rove_memory(-TALLY_BYTES);
}
