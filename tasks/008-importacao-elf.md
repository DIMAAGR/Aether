# AET-008 — Resolver a primeira importação ELF

**Estado** — Concluída em 4 de dezembro de 2026.

**Dependências** — [AET-005](005-suite-diferencial.md), [AET-007](007-relocacao-e-relro.md).

- [x] Executar a mesma importação no Aether e no Android de referência, com controles positivo, negativo, de símbolo ausente e de biblioteca ausente.
- [x] Registrar o caminho de resolução, a fronteira ABI, a propriedade do provedor e a evidência de liberação parcial.

A consolidação publicada em `b3f0e55` corrigiu a transição de propriedade da reserva. O teste de erro real de munmap confere que a reserva continua ocupada e que Drop a libera. Outro teste ocupa novamente o endereço após uma liberação bem-sucedida e verifica que Drop preserva o novo mapeamento. [Testes do backend](../src/platforms/macos/memory/mod.rs)

## Contrato demonstrado

O consumidor declara `DT_NEEDED=libaether_provider.so` e `DT_RUNPATH=$ORIGIN`. O runner lê o arquivo irmão uma vez, confere sua identidade ELF pelo SONAME e carrega a provedora como dependência da consumidora. Para a referência indefinida a `aether_scale`, o loader encontra a definição pela GNU hash da provedora e escreve o endereço da função mais o addend no slot `R_AARCH64_ABS64` em `0x8318`. A escrita ocorre na página gravável antes de selar RELRO. O código ARM64 emitido pelo NDK lê esse slot e chama a função. A execução das chamadas seguintes dispensa busca, callback ou trampoline do Aether. [Fontes e reprodução](../tests/fixtures/elf-import/README.md)

A fronteira exercitada é `int64_t f(int64_t)`, com argumento e retorno em `x0`. A provedora multiplica o argumento por três e a consumidora soma dois. O arquivo provedor pode ser removido do diretório depois da vinculação e antes da chamada. O teste observa o retorno correto e confirma que o dono mantém as páginas até liberar a consumidora e, em seguida, a provedora. Erros de vinculação provocam rollback. Em cada liberação explícita, o backend consulta o intervalo no kernel. [Testes de propriedade e admissão](../tests/imports.rs)

| Caso | Aether no macOS ARM64 | Bionic no Android ARM64 |
| --- | --- | --- |
| `reloc_abs`, fixture histórica com o SHA-256 iniciado por `a1c815ca` | A definição pertence à própria imagem. `aether_abs_call(4)` retorna `7`. | Mesmo artefato, retorno, regiões e liberação. |
| Importação, argumentos `5` e `-4` | Retornos `17` e `-10`. Cada ELF ocupa 49 152 bytes. | Mesmos retornos, extensão e proteções nas duas imagens. |
| Símbolo importado `xether_scale` ausente | Diagnóstico em `0x8318` com os dois SONAMEs e o símbolo. Rollback de 49 152 bytes em cada imagem confirmado. | `dlopen` identifica o símbolo ausente e o consumidor. A medição do rollback interno é específica do Aether. |
| Arquivo provedor ausente | Rejeição em `DT_NEEDED`, antes de mapear. | `dlopen` identifica a mesma biblioteca ausente. |

## Resultados

Revisão executada `a07084f`, macOS 27.0 (26A428), Rust 1.100.1, NDK r28c, Android 15 API 35 ARM64 de 16 KiB. O driver verifica o hash do consumidor e do provedor e compara as regiões das duas imagens após a carga e depois da liberação. Os 38 casos anteriores conservaram os hashes, inclusive o APK do Native Probe. Entre esses 38, o total estritamente equivalente passou de 29 para 30. [Execução por caso](../tests/differential/resultados/aet-008-android15-16k.json) · [Referência fixada](../tests/differential/reference.lock)

| Indicador | Consolidação | AET-008 |
| --- | ---: | ---: |
| Testes convencionais aprovados / descobertos | 85/85 | 91/91 |
| Compatibilidade no escopo suportado | 23/27 | 26/30 (86,7%) |
| Equivalência diferencial geral | 29/38 | 34/42 (81,0%) |
| Casos diferenciais executados | 38/38 | 42/42 |
| Conformidade de segurança | 9/9 | 9/9 |
| Classificações esperadas na baseline | 38/38 | 42/42 |

Sete diferenças conhecidas e uma divergência de diagnóstico continuam na contagem estrita. As faltas com SIGBUS e SIGSEGV seguem na AET-017. O backend macOS testado concede leitura efetiva ao pedido de execução exclusiva, e o Aether mantém a rejeição desse segmento. Os destinos de relocação e intervalos RELRO inválidos conservam as rejeições antecipadas de segurança. A divergência do ELF de 4 KiB permanece na AET-061. [Consolidação e experimentos](../docs/engineering/consolidacao-pre-aet-008.md) · [Contagem convencional](../tests/differential/resultados/aet-008-correctness.json)

## Direção upstream e limite da prova

A decisão local cobre um SONAME conhecido, uma provedora folha e funções sem versão em ELF de 16 KiB. A provedora fica restrita ao diretório do consumidor. O caminho de APK continua exercitado com o Native Probe autocontido. A resolução geral entre namespaces, interposição, versões, PLT, TLS e inicializadores exigem contratos adicionais. Reavaliar o uso do linker Bionic no bootstrap do processo ELF antes de ampliar este recorte. [AET-011](011-entrada-processo-elf.md) · [AET-012](012-bionic-e-linker.md)

Na revisão de fonte `android-15.0.0_r1`, o linker Bionic percorre `DT_NEEDED`, considera `DT_RUNPATH` e acessibilidade no namespace. Para ABS64, combina o endereço resolvido com o addend RELA. No dispositivo de referência, `dlopen(RTLD_NOW | RTLD_LOCAL)` exercita o linker da imagem fixada. O código Rust implementa somente o contrato descrito acima. [Busca de dependências no Bionic](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker.cpp#L1058-L1077) · [Relocação no Bionic](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker_relocate.cpp#L325-L338)
