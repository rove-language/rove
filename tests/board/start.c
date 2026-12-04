/* The emulated chip starts here: the stack, then the C library's own start. */
extern void _start(void);
extern char __stack;
void Reset_Handler(void) { _start(); for (;;) {} }
void Fault_Handler(void) { for (;;) {} }
__attribute__((section(".vectors"), used)) void *const vectors[16] = { &__stack, Reset_Handler, Fault_Handler, Fault_Handler, Fault_Handler, Fault_Handler, Fault_Handler };
