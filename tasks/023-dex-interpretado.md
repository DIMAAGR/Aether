# AET-023 — Executar uma classe DEX com ART interpretado

**Estado** — Bloqueada no bootstrap do Bionic após a construção do heap alto. O loader padrão carregou a APEX experimental e o ART criou o heap SemiSpace. A descoberta da pilha inicial via `/proc/self/stat` bloqueou a execução antes da classe DEX. [Evidência da APEX](evidencias/023-art-high-heap-apex.txt)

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

O fluxo Soong do pin precisa de um checkout Linux x86-64. A admissão no runner de cada ELF produzido depende de auditoria própria. A prova do componente valida o codec e a arena em isolamento.

O fluxo upstream de build isolada usa `master-art` e `banchan`. No Arch disponível, só três prebuilts do recorte r1 somam 33,87 GiB de checkout contra 30,34 GiB livres. O recorte esparso e a configuração unbundled ainda precisam de validação. [Pesquisa de build e orçamento](../docs/research/art-mainline-build.md)

A receita Colab prepara o manifesto reduzido, a validação do grafo Soong, a retomada por checkpoints no Drive e a coleta dos relatórios ELF. [Receita](../tests/fixtures/dex-probe/art_high_heap/COLAB.md)

O primeiro sync no Colab chegou a `m -j2 nothing`. O Soong abortou ao gerar `runtime-module-host-exports` porque o checkout em fonte de Bionic selecionou um `linkerconfig` pré-compilado para o snapshot. A nova seleção segue a composição upstream com Bionic e i18n por `prebuilts/runtime` e reaproveita os 227 projetos já sincronizados. [Diagnóstico e migração](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#atualizar-o-checkout-de-234-projetos)

```sh
tests/differential/art-macos.sh
tests/differential/art-low4g.sh
```

[Diferencial da fronteira ART](../tests/differential/resultados/aet-023-art-heap.json)

## APEX produzida no Colab

A APEX `com.android.art.apex` fornecida tem SHA-256 `b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943`. O manifesto resolvido declara 233 projetos Android 15 r1 e bate com os pins da AET-022 para ART, libcore, Bionic e prebuilts Runtime. Os três patches, o lock de fontes e o auditor têm os mesmos hashes da árvore local. `colab.sh`, `build-apex.sh` e `mainline-manifest.py` têm hashes divergentes e o ZIP fornece seus digests, sem o conteúdo desses três scripts. A receita local, portanto, ainda carece da revisão exata que gerou o export.

A assinatura v3 do contêiner e a árvore AVB do payload foram verificadas. O certificado do contêiner e a chave pública AVB correspondem às chaves de teste do ART r1. A auditoria local comparou 87 arquivos e dois aliases do payload com o relatório do Colab. Dos 72 ELFs, 41 são AArch64 e todos esses têm `PT_LOAD` compatíveis com 16 KiB, com ausência de W+X nos segmentos. `libart.so` usa 2 MiB de alinhamento e os outros 40 usam 16 KiB. `libartbase.so` exporta a base e as rotinas de reserva e recuperação da arena. `libart.so` contém a restrição de perfil e entrou no heap alto em execução. [Formato APEX](https://source.android.com/docs/core/ota/apex) · [Páginas de 16 KiB](https://source.android.com/docs/core/architecture/16kb-page-size/16kb) · [Evidência](evidencias/023-art-high-heap-apex.txt)

O snapshot experimental substitui cinco ELF e `core-libart.jar` da mesma APEX. `dalvikvm64`, os demais ELF e quatro JARs desse recorte têm os mesmos hashes da referência. Bionic, i18n, statsd e configuração de namespaces vêm do snapshot da AET-022. Para o recorte, todos os nomes `DT_NEEDED` têm candidatos no snapshot. O Bionic resolveu em execução o conjunto exigido até o heap. A auditoria registra as versões requeridas. `libz.so` e as bibliotecas statsd da referência exportam nomes sem as versões presentes nos imports do ART. A resolução observada vale até o ponto exercitado pelo linker. A admissão de código e RELRO continua vinculada ao SHA de cada ELF. Adaptou-se o único acesso explícito a x18 da nova `libart.so`, com o opcode já admitido na original.

### Comparação de execução

O driver usa W^X, loader padrão, nenhuma feature opcional e o caminho `-Xint -Xusejit:false -Xnoimage-dex2oat`. O Mac solicita SemiSpace e a execução registra `Using CollectorTypeSS GC.`, o fallback sem imagem e `Heap() exiting` após mapear os espaços altos. O Android usa CMC e os mesmos DEX das fixtures. O resultado de construir o heap é anterior à primeira execução de bytecode e à primeira coleta observada.

| Fixture | Android 15 de referência | Aether no Mac |
| --- | --- | --- |
| Retorno e exceção capturada | `dex: 42` e `NumberFormatException`, status 0 | Bloqueada na consulta de pilha, status 3 do worker |
| Exceção propagada | `IllegalStateException: aether-dex-probe`, status 1 | Mesmo bloqueio, classe ainda indisponível |
| Nulo, objetos, campos, arrays, primitivas, CAS e roots | Saída esperada e GC explícito CMC confirmado | Mesmo bloqueio, sem resultado gerenciado |
| Memória e recuperação após GC | RSS de 36.608 → 102.016 → 36.864 KiB. Heap Java de 953.968 → 67.751.536 → 626.288 bytes | Mesmo bloqueio, sem dados do runtime gerenciado |

O primeiro bloqueio após o heap foi a sondagem de `SA_UNSUPPORTED` em `rt_sigaction`. A implementação limpa esse bit na resposta e preserva os flags suportados. A fixture diferencial de sinais confirma a consulta e a retomada nos dois ambientes. `getrlimit(RLIMIT_STACK)` passa a retornar os limites efetivos da reserva inicial do convidado, 1 MiB nesse perfil. A referência informou limite suave de 8 MiB e limite máximo ilimitado. Em seguida, o Bionic recebeu `ENOENT` ao abrir `/proc/self/stat`. O syscall 240 registrado depois faz parte do aborto provocado por essa falha. A referência mostra que a descoberta da pilha também usa `/proc/self/maps`, seguida mais tarde por `clone` para as threads do ART. A integração depende agora de uma visão de procfs restrita ao convidado e do contrato de criação de threads. [AET-018](018-dependencias-de-syscall.md) · [Contrato de `sigaction`](https://man7.org/linux/man-pages/man2/rt_sigaction.2.html)

### Reproduzir o recorte

Com o Android de referência ativo e `debugfs` de e2fsprogs disponível, a partir da raiz do repositório:

```sh
tests/differential/art-reference.sh
tests/differential/art-reference.sh references
tests/differential/art-reference.sh memory
python3 tests/differential/art-assets.py
python3 tests/differential/art-high-heap-apex.py /caminho/Aether-ART-HighHeap.zip --run
```

O roteiro reextrai o payload da APEX pinada para uma árvore temporária, confronta hashes e ELF e prepara um snapshot distinto dos artefatos originais. `--debugfs` aceita o caminho do executável quando ele fica fora do PATH. O JSON de auditoria, os status e as saídas integrais ficam em `target/differential/art/high-heap-apex`.

### Regressão

`tests/verify.sh --android` passou com 131/131 testes convencionais, 72/72 classificações esperadas e 11/11 verificações de segurança. A comparação com a baseline conservou hashes estáveis, resultados, regiões e liberação dos 72 casos. A prova do componente recompilado retornou 42 nos dois ambientes com o mesmo ELF, incluindo referência compactada, poison, forwarding, CAS e recuperação de páginas. [Resultados](evidencias/023-art-high-heap-apex.txt) · [Baseline diferencial](../tests/differential/resultados/m03-native-android15-16k.json)
