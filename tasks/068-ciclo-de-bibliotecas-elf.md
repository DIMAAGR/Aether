# AET-068 — Validar inicialização e finalização de bibliotecas ELF

**Estado** — Concluída em 4 de dezembro de 2026.

**Dependências** — [AET-008](008-importacao-elf.md).

## Entrega

Uma prova com bibliotecas próprias que declarem dependências e exercitem inicializadores ou finalizadores, quando esses contratos forem exigidos pelo caminho nativo.

## Critérios de conclusão

- [x] Registrar as dependências declaradas em `DT_NEEDED` e comparar com Android a resolução e a ordem dos inicializadores exigidos.
- [x] Exercitar o finalizador nos casos suportados e comparar o encerramento e a liberação de recursos com a referência.
- [x] No caso de dependência ausente, relatar a causa sem apresentar inicialização concluída.

## Resultado

**Condição.** Bibliotecas NDK com construtores ou destrutores C/C++ trazem `DT_INIT_ARRAY` e `DT_FINI_ARRAY`. Antes desta tarefa, o loader as recusava. O contrato passa a ser exigido pelo caminho nativo.

**Fixture.** `elf-lifecycle` ([fontes e build](../tests/fixtures/elf-lifecycle/build.sh)). A consumidora `libaether_lifecycle.so` declara `DT_NEEDED=libaether_provider.so` e `DT_RUNPATH=$ORIGIN`.
- **Provedora:** um inicializador, que acrescenta o dígito 1 a um traço, e um finalizador, que reporta 6.
- **Consumidora:** dois inicializadores com prioridade (2 e 3) e dois finalizadores (5 e 4). Ela chama a provedora por ponteiros ABS64 em RELRO.
- Cada inicializador confere `argc`, `argv` e `envp`. Se faltarem, registra 9.
- `aether_lifecycle(callback)` guarda um callback do host para os finalizadores e devolve o traço.

| Observação | Aether (macOS 27.0, M3) | Android 15 de referência |
| --- | --- | --- |
| Ordem dos inicializadores, com `argc`, `argv` e `envp` | `123`: provedora antes da consumidora, cada array na ordem | `123` |
| Finalizadores no encerramento | `4`, `5`, `6`: a consumidora em ordem inversa, depois a provedora | `4`, `5`, `6` no `dlclose` |
| Liberação | As duas reservas confirmadas vazias pelo kernel, depois dos finalizadores | As duas imagens fora de `/proc/self/maps` |
| Provedora ausente | Rejeitada em `DT_NEEDED`, antes de mapear, sem inicializador | `dlopen` recusa a mesma biblioteca ausente |

Os dois casos, `lifecycle_order` e `lifecycle_missing_library`, foram classificados como equivalentes ([evidência](../tests/differential/resultados/aet-068-android15-16k.json)). Os testes sem emulador estão em [`tests/lifecycle.rs`](../tests/lifecycle.rs). Um deles muda o addend da relocação do primeiro slot para apontar para dados: o parse recusa a imagem antes do mapeamento, sem executar nada.

**Contrato implementado.** Isto segue `soinfo::call_constructors` e `call_destructors` do Bionic `android-15.0.0_r1`:
- `DT_INIT_ARRAY` roda depois da relocação e do selo de RELRO, com as dependências antes e cada array na ordem.
- `DT_FINI_ARRAY` roda em ordem inversa antes da liberação, com a consumidora antes da provedora.
- Slots 0 ou -1 sem relocação são ignorados.
- Antes do mapeamento, cada slot precisa de uma `R_AARCH64_RELATIVE` para um `PT_LOAD` executável da própria imagem.
- Os inicializadores recebem `argc`, `argv` e `envp` do processo do runner, como o `dlopen` entrega os do processo Android.

**Fora do recorte.**
- `DT_INIT` e `DT_FINI` isolados e `DT_PREINIT_ARRAY` continuam recusados com causa explícita.
- Slots com símbolo importado também são recusados.
- Inicializadores de bibliotecas com TLS, syscalls ou x18 seguem os limites da chamada (`LoadedImage::call`).
- Não há contagem de referências entre `dlopen`s, porque o runner carrega e libera uma vez.

[Inicialização no Bionic](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker_soinfo.cpp) · [Marcos do Aether Probe](../docs/roadmap/roadmap.md#provas-incrementais)
