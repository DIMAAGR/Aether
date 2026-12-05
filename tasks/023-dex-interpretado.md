# AET-023 — Executar uma classe DEX com ART interpretado

**Estado** — Bloqueada na build completa da variante de heap alto. O componente de referências do ART pinado já executou no Mac pelo Aether com Bionic original e no Android de referência. DEX no Mac continua pendente. [Evidência](evidencias/023-art-high-heap-component.txt)

**Dependências** — [AET-014](014-tls-e-registros.md), [AET-015](015-contratos-linux-memoria.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md), [AET-018](018-dependencias-de-syscall.md), [AET-022](022-artefatos-art.md). O [teste de namespaces](013-namespaces-linker.md) valida a política de visibilidade do Bionic usada pelo modelo.

## Critérios

- [ ] Comparar no Mac e no Android de referência a saída, status e comportamento de uma exceção controlada.
- [x] Registrar coletor, imagem de boot e a primeira dependência de ambiente ausente observada no processo.
- [x] Provar o codec e a arena da variante no mesmo ELF nos dois ambientes.
- [ ] Inicializar a APEX recompilada, executar DEX e validar GC móvel, raízes e barreiras no Mac.
- [ ] Medir CPU, memória e recuperação do runtime gerenciado completo no Mac.

## Resultado

O mesmo `dalvikvm64` ARM64 e a mesma `libart.so` originais rodaram no M3 e na referência Android 15. O Mac executou a entrada nativa do launcher, chegou à inicialização do ART com o coletor CC e confirmou o fallback sem imagem de boot. A referência usou CMC. O código do Aether conserva o ELF em disco. Somente as instruções auditadas de TLS, x18 e chamadas Linux recebem adaptação localizada nas páginas publicadas em RX.

Na criação do espaço não móvel, o ART pediu 64 MiB com endereço preferido `0x10000000`. O `mmap` do Darwin devolveu um endereço acima de 4 GiB. O runner liberou o mapeamento alternativo e registrou o impedimento. A tentativa exploratória anterior mostrou o ART liberando retornos altos e varrendo a faixa baixa. A prova isolada demonstrou a indisponibilidade dessa faixa no perfil convencional. [`mmap` no macOS e Android](evidencias/024-low4g.txt) · [ADR 015](../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art)

| Caso | Android de referência | macOS ARM64 |
| --- | --- | --- |
| Retorno e exceção capturada | `dex: 42`, `exception: NumberFormatException`, status 0 | ART chegou ao heap, bloqueio por endereço, status 3 do diagnóstico |
| Exceção propagada | `IllegalStateException: aether-dex-probe`, status 1 | Mesmo bloqueio, antes de carregar a classe |

O relatório registra o comportamento executado no Android e a fronteira observada no Mac. A prova de heap alto demonstrou os contratos de memória e de reconstrução na fixture própria. A preferência para retomar o DEX é uma variante em fonte da revisão pinada, com perfil interpretado e teste comparável de retorno e exceções. O ELF original segue como controle da referência e da rota de faixa baixa. [Arena e alternativas](../docs/research/art-high-heap.md) · [Inventário de syscalls](018-dependencias-de-syscall.md)

## Integração da variante

Os patches versionados introduzem o codec de 32 bits, a arena possuída pelo runtime e consumidores selecionados do interpretador. O ELF do componente usa os tipos reais `CompressedReference`, `HeapReference` e `LockWord`. O mesmo SHA-256 verificou nulo, referências envenenadas, forwarding, CAS e recuperação de páginas em ambos os ambientes. O runner macOS manteve as mediações e o linker Bionic originais. A nova fixture DEX de campos, arrays, primitivas, CAS e raízes passou no ART original Android com GC explícito. [Patches e build](../tests/fixtures/dex-probe/art_high_heap/README.md) · [Evidência](evidencias/023-art-high-heap-component.txt)

A APEX inteira não foi produzida no host Darwin ARM64. O fluxo Soong do pin precisa de um checkout Linux x86-64 com os insumos coerentes. A admissão no runner de cada ELF produzido depende de auditoria própria. A prova do componente não executa o interpretador nem o coletor.

O fluxo upstream de build isolada usa `master-art` e `banchan`. No Arch disponível, só três prebuilts do recorte r1 somam 33,87 GiB de checkout contra 30,34 GiB livres. O recorte esparso e a configuração unbundled ainda precisam de validação. [Pesquisa de build e orçamento](../docs/research/art-mainline-build.md)

A receita Colab prepara o manifesto reduzido, a validação do grafo Soong, a retomada por checkpoints no Drive e a coleta dos relatórios ELF. A build da APEX e sua admissão no runner aguardam execução. [Receita](../tests/fixtures/dex-probe/art_high_heap/COLAB.md)

O primeiro sync no Colab chegou a `m -j2 nothing`. O Soong abortou ao gerar `runtime-module-host-exports` porque o checkout em fonte de Bionic selecionou um `linkerconfig` pré-compilado para o snapshot. A nova seleção segue a composição upstream com Bionic e i18n por `prebuilts/runtime` e reaproveita os 227 projetos já sincronizados. [Diagnóstico e migração](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#atualizar-o-checkout-de-234-projetos)

```sh
tests/differential/art-macos.sh
tests/differential/art-low4g.sh
```

[Diferencial da fronteira ART](../tests/differential/resultados/aet-023-art-heap.json)
