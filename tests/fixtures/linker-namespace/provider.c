__attribute__((visibility("default")))
int aether_namespace_value(void) {
    return NAMESPACE_VALUE;
}

__attribute__((visibility("hidden"), used))
int aether_namespace_hidden(void) {
    return -1;
}
