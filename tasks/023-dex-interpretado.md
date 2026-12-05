# AET-023 — Executar uma classe DEX com ART interpretado

**Estado** — Bloqueada no runner convencional. A AET-024 verificou uma arena alta isolada. A execução do DEX no Mac aguarda um ART compatível com essa arena ou a prova opcional de faixa baixa. [AET-024](024-alternativas-art.md)

**Dependências** — [AET-014](014-tls-e-registros.md), [AET-015](015-contratos-linux-memoria.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md), [AET-018](018-dependencias-de-syscall.md), [AET-022](022-artefatos-art.md). O [teste de namespaces](013-namespaces-linker.md) valida a política de visibilidade do Bionic usada pelo modelo.

## Critérios

- [ ] Comparar no Mac e no Android de referência a saída, status e comportamento de uma exceção controlada.
- [x] Registrar coletor, imagem de boot e a primeira dependência de ambiente ausente observada no processo.

## Resultado

O mesmo `dalvikvm64` ARM64 e a mesma `libart.so` originais rodaram no M3 e na referência Android 15. O Mac executou a entrada nativa do launcher, chegou à inicialização do ART com o coletor CC e confirmou o fallback sem imagem de boot. A referência usou CMC. O código do Aether conserva o ELF em disco. Somente as instruções auditadas de TLS, x18 e chamadas Linux recebem adaptação localizada nas páginas publicadas em RX.

Na criação do espaço não móvel, o ART pediu 64 MiB com endereço preferido `0x10000000`. O `mmap` do Darwin devolveu um endereço acima de 4 GiB. O runner liberou o mapeamento alternativo e registrou o impedimento. A tentativa exploratória anterior mostrou o ART liberando retornos altos e varrendo a faixa baixa. A prova isolada demonstrou a indisponibilidade dessa faixa no perfil convencional. [`mmap` no macOS e Android](evidencias/024-low4g.txt) · [ADR 015](../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art)

| Caso | Android de referência | macOS ARM64 |
| --- | --- | --- |
| Retorno e exceção capturada | `dex: 42`, `exception: NumberFormatException`, status 0 | ART chegou ao heap, bloqueio por endereço, status 3 do diagnóstico |
| Exceção propagada | `IllegalStateException: aether-dex-probe`, status 1 | Mesmo bloqueio, antes de carregar a classe |

O relatório registra o comportamento executado no Android e a fronteira observada no Mac. A prova de heap alto demonstrou os contratos de memória e de reconstrução na fixture própria. A preferência para retomar o DEX é uma variante em fonte da revisão pinada, com perfil interpretado e teste comparável de retorno e exceções. O ELF original segue como controle da referência e da rota de faixa baixa. [Arena e alternativas](../docs/research/art-high-heap.md) · [Inventário de syscalls](018-dependencias-de-syscall.md)

```sh
tests/differential/art-macos.sh
tests/differential/art-low4g.sh
```

[Diferencial da fronteira ART](../tests/differential/resultados/aet-023-art-heap.json)
