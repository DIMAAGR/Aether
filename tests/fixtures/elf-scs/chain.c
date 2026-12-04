static volatile long delta = 3;

__attribute__((noinline))
static long leaf(long input) {
    return input * delta;
}

__attribute__((noinline))
static long middle(long input) {
    return leaf(input) + delta;
}

__attribute__((visibility("default")))
long aether_scs_chain(long input) {
    return middle(input) + delta;
}
