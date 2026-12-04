/*
 * Native Probe (AET-065): biblioteca ELF Android ARM64 mínima.
 *
 * `int aether_probe(void)` devolve uma constante definida no build. O build
 * principal devolve 42; o build de controle usa outro valor pelo mesmo
 * caminho, para ligar o retorno observado ao binário carregado.
 *
 * Sem dependências externas, TLS, inicializadores, relocações nem syscalls.
 */

#ifndef AETHER_PROBE_RESULT
#error "defina AETHER_PROBE_RESULT no build"
#endif

__attribute__((visibility("default")))
int aether_probe(void) {
    return AETHER_PROBE_RESULT;
}
