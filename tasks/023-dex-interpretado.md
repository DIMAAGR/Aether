# AET-023 — Executar uma classe DEX com ART interpretado

**Estado** — Concluída em 6 dez. 2026. A APEX recompilada com o 0004 (`d07ebc31…`) inicializou no Mac com o loader padrão, sem MAP_JIT. Retorno, exceções, raízes, barreiras, GC móvel com heap verificado e recuperação de objetos grandes equivalem ao Android. CPU, memória e GC foram medidos contra a mesma `libart` no emulador e contra o ART original. [Evidência](evidencias/023-apex-0004.txt) · [Amostras](evidencias/023-apex-0004-resumo.tsv)

**Dependências** — [AET-014](014-tls-e-registros.md), [AET-015](015-contratos-linux-memoria.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md), [AET-018](018-dependencias-de-syscall.md), [AET-022](022-artefatos-art.md). O [teste de namespaces](013-namespaces-linker.md) valida a política de visibilidade do Bionic usada pelo modelo.

## Critérios

- [x] Comparar no Mac e no Android de referência a saída, status e comportamento de uma exceção controlada.
- [x] Registrar coletor, imagem de boot e a primeira dependência de ambiente ausente observada no processo.
- [x] Provar o codec e a arena da variante no mesmo ELF nos dois ambientes.
- [x] Inicializar a APEX recompilada, executar DEX e validar GC móvel, raízes e barreiras no Mac.
- [x] Medir CPU, memória e recuperação do runtime gerenciado completo no Mac.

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

O fluxo Soong do pin requer um checkout Linux x86-64; a compilação da APEX desta prova foi concluída no Colab. A admissão no runner de cada ELF produzido depende de auditoria própria. A prova do componente valida o codec e a arena em isolamento. [APEX final](evidencias/023-apex-0004.txt)

O fluxo upstream de build isolada usa `master-art` e `banchan`. No Arch disponível, só três prebuilts do recorte r1 somam 33,87 GiB de checkout contra 30,34 GiB livres. O recorte esparso e a configuração unbundled ainda precisam de validação. [Pesquisa de build e orçamento](../docs/research/art-mainline-build.md)

A receita Colab prepara o manifesto reduzido, a validação do grafo Soong, a retomada por checkpoints no Drive e a coleta dos relatórios ELF. [Receita](../tests/fixtures/dex-probe/art_high_heap/COLAB.md)

O primeiro sync no Colab chegou a `m -j2 nothing`. O Soong abortou ao gerar `runtime-module-host-exports` porque o checkout em fonte de Bionic selecionou um `linkerconfig` pré-compilado para o snapshot. A nova seleção segue a composição upstream com Bionic e i18n por `prebuilts/runtime` e reaproveita os 227 projetos já sincronizados. [Diagnóstico e migração](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#atualizar-o-checkout-de-234-projetos)

```sh
tests/differential/art-macos.sh
tests/differential/art-low4g.sh
```

[Diferencial da fronteira ART](../tests/differential/resultados/aet-023-art-heap.json)

## APEX produzida no Colab

A APEX `com.android.art.apex` fornecida tem SHA-256 `b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943`. O manifesto resolvido declara 233 projetos Android 15 r1 e bate com os pins da AET-022 para ART, libcore, Bionic e prebuilts Runtime. Os três patches, o lock de fontes e o auditor têm os mesmos hashes da árvore local. `colab.sh`, `build-apex.sh` e `mainline-manifest.py` têm hashes divergentes e o ZIP fornece seus digests, sem o conteúdo desses três scripts. O checkpoint `recipe.tar` do Colab foi recuperado do Drive. Os três scripts exatos estão em `colab_export/` e os oito insumos da receita batem com o inventário do ZIP. [Proveniência recuperada](evidencias/023-art-procfs-threads.txt)

A assinatura v3 do contêiner e a árvore AVB do payload foram verificadas. O certificado do contêiner e a chave pública AVB correspondem às chaves de teste do ART r1. A auditoria local comparou 87 arquivos e dois aliases do payload com o relatório do Colab. Dos 72 ELFs, 41 são AArch64 e todos esses têm `PT_LOAD` compatíveis com 16 KiB, com ausência de W+X nos segmentos. `libart.so` usa 2 MiB de alinhamento e os outros 40 usam 16 KiB. `libartbase.so` exporta a base e as rotinas de reserva e recuperação da arena. `libart.so` contém a restrição de perfil e entrou no heap alto em execução. [Formato APEX](https://source.android.com/docs/core/ota/apex) · [Páginas de 16 KiB](https://source.android.com/docs/core/architecture/16kb-page-size/16kb) · [Evidência](evidencias/023-art-high-heap-apex.txt)

O snapshot experimental substitui cinco ELF e `core-libart.jar` da mesma APEX. `dalvikvm64`, os demais ELF e quatro JARs desse recorte têm os mesmos hashes da referência. Bionic, i18n, statsd e configuração de namespaces vêm do snapshot da AET-022. Para o recorte, todos os nomes `DT_NEEDED` têm candidatos no snapshot. O Bionic resolveu em execução o conjunto exigido até o heap. A auditoria registra as versões requeridas. `libz.so` e as bibliotecas statsd da referência exportam nomes sem as versões presentes nos imports do ART. A resolução observada vale até o ponto exercitado pelo linker. A admissão de código e RELRO continua vinculada ao SHA de cada ELF. Adaptou-se o único acesso explícito a x18 da nova `libart.so`, com o opcode já admitido na original.

### Primeira tentativa de execução

O driver usa W^X, loader padrão, nenhuma feature opcional e o caminho `-Xint -Xusejit:false -Xnoimage-dex2oat`. O Mac solicita SemiSpace e a execução registra `Using CollectorTypeSS GC.`, o fallback sem imagem e `Heap() exiting` após mapear os espaços altos. O Android usa CMC e os mesmos DEX das fixtures. O resultado de construir o heap é anterior à primeira execução de bytecode e à primeira coleta observada.

| Fixture | Android 15 de referência | Aether no Mac |
| --- | --- | --- |
| Retorno e exceção capturada | `dex: 42` e `NumberFormatException`, status 0 | Bloqueada na consulta de pilha, status 3 do worker |
| Exceção propagada | `IllegalStateException: aether-dex-probe`, status 1 | Mesmo bloqueio, classe ainda indisponível |
| Nulo, objetos, campos, arrays, primitivas, CAS e roots | Saída esperada e GC explícito CMC confirmado | Mesmo bloqueio, sem resultado gerenciado |
| Memória e recuperação após GC | RSS de 36.608 → 102.016 → 36.864 KiB. Heap Java de 953.968 → 67.751.536 → 626.288 bytes | Mesmo bloqueio, sem dados do runtime gerenciado |

O primeiro bloqueio após o heap foi a sondagem de `SA_UNSUPPORTED` em `rt_sigaction`. A implementação limpa esse bit na resposta e preserva os flags suportados. A fixture diferencial de sinais confirma a consulta e a retomada nos dois ambientes. `getrlimit(RLIMIT_STACK)` passa a retornar os limites efetivos da reserva inicial do convidado, 1 MiB nesse perfil. A referência informou limite suave de 8 MiB e limite máximo ilimitado. Em seguida, o Bionic recebeu `ENOENT` ao abrir `/proc/self/stat`. O syscall 240 registrado depois faz parte do aborto provocado por essa falha. A referência mostra que a descoberta da pilha também usa `/proc/self/maps`, seguida mais tarde por `clone` para as threads do ART. Esse foi o ponto de parada da primeira tentativa. [AET-018](018-dependencias-de-syscall.md) · [Contrato de `sigaction`](https://man7.org/linux/man-pages/man2/rt_sigaction.2.html)

### DEX real com ProcFS e threads

Esta etapa registrou a primeira execução de DEX no Mac e os bloqueios observados antes da contabilidade de memória.

O ProcFS usa a identidade, o SP inicial, o nome do líder, a contagem de threads e os mapeamentos autorizados da sessão. Cada descritor gera seu conteúdo na primeira leitura e atualiza a visão ao reler desde o início. `maps` relata a proteção efetiva dentro dos intervalos pertencentes ao convidado. Campos de `stat` ainda sem contabilidade própria, como tempos de CPU e RSS, têm valor zero neste recorte. O estado `R` representa a sessão em execução. Estados de escalonamento do líder e contabilidade completa ainda não têm cobertura. A fixture Bionic compara formato, pilha, permissões, offsets, cursor e liberação nos dois sistemas. Um teste no host confirma que um mapeamento externo à sessão fica ausente de `maps`. [Contrato e revisão](../docs/decisions/decisoes.md#adr-016--procfs-por-sessão-e-threads-do-bionic)

O `clone` original do Bionic cria uma thread Darwin com pilha e TLS do convidado. As duas threads da fixture comprovam TIDs distintos, TLS independente, futex e join. No ART, o trace mostra criação de threads, entrega direcionada de sinal, espera síncrona e liberação da pilha das threads destacadas após o retorno à pilha Darwin. Os casos abaixo usam a mesma APEX auditada, o loader padrão, W^X e interpretação sem JIT e sem imagem de boot. [Evidência](evidencias/023-art-procfs-threads.txt)

| Fixture | Android 15 de referência | Aether no Mac |
| --- | --- | --- |
| Retorno e exceção capturada | `dex: 42`, `exception: NumberFormatException`, status 0 | Mesma saída e `exit_group=0` |
| Exceção propagada | `IllegalStateException: aether-dex-probe` em `DexProbe.java:15`, status 1 | Mesma exceção e frame, `exit_group=1` |
| Nulo, campos, arrays, primitivas, CAS e roots | Saída esperada e coleta explícita CMC | ART chega à coleta SemiSpace e falha na checagem de limites em `space_bitmap.cc:212`. Validação após GC pendente |
| Memória e recuperação após GC | RSS, PSS, páginas privadas modificadas e heap Java registrados antes, durante e depois da coleta | Java chega à leitura de `/proc/self/status` e recebe `ENOENT`. A fixture usa também `/proc/self/smaps_rollup` |

A checagem de `SweepWalk` recebeu os índices `1887488`, `1903872` e `2002176` em três execuções, para um bitmap de `16384` palavras. A origem e o intervalo que produziram os índices foram identificados na investigação abaixo. A syscall 121 pendente apareceu durante o diagnóstico fatal e não explica a checagem que disparou o aborto. O contrato de memória requer atribuir páginas e picos ao convidado e testar a recuperação após GC. [ART r1](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/accounting/space_bitmap.cc#212)

### Origem da divergência em SweepWalk

Observaram-se as duas instâncias de `SpaceBitmap::SweepWalk` na APEX pinada com breakpoints de hardware. O espaço não móvel usa sua base alta e o primeiro índice final, 31, cabe no bitmap. O segundo sweep pertence a `free list large object space`. A arena começava em `0x7b00000000`, e a varredura recebeu `[0x7b24004000, 0x7b34004000)`. Ambos os intervalos efetivos estavam em RW. O backing dos bitmaps vivo e de marcação começava em `0x1062e8000` e `0x106308000`. Cada bitmap tinha 128 KiB e descrevia o intervalo iniciado em zero. [Captura e hashes](evidencias/023-art-sweep-procfs.txt)

O codec representa `0x7b24004000` como offset `0x24004000` e recupera o endereço somando a base da arena. Nulo continua zero. O GC recebe o endereço nativo e precisa subtrair a origem da cobertura antes de enumerar os bits. `DiscontinuousSpace` ainda inicializava essa origem com zero nos bitmaps de objetos grandes. Para o último byte do sweep, a fórmula `(fim − base − 1) / (4096 × 64)` deu `2018560` com origem zero e `3328` com a base correta. A capacidade de `16384` palavras comporta o segundo valor. `4096` é a granularidade da representação do bitmap, independente das páginas efetivas de 16 KiB. A variante do ART precisa compartilhar a origem do codec na criação dos bitmaps. Os mapeamentos do Aether estavam de acordo com a arena. [DiscontinuousSpace](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/space/space.cc#79) · [SweepWalk](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/accounting/space_bitmap.cc#190)

O [patch 0004](../tests/fixtures/dex-probe/art_high_heap/0004-large-object-bitmap-base.patch) altera só a criação dos dois bitmaps no perfil alto. O intervalo torna-se `[base, base + 4 GiB)`. O arredondamento do ART resulta nos mesmos 128 KiB por bitmap. A prova compila o construtor e executa a geometria, o codec e alocações nas extremidades úteis com o código da revisão pinada. A integração recompilou `space.cc` em `libart-runtime`, religou `libart.so` e empacotou outra `com.android.art.apex`. Se a variante de distribuição incluir `libartd.so`, seu `libartd-runtime` também compila a unidade. O patch de fonte usa a base já exportada por `libartbase.so` e preserva interfaces para Bionic, libcore e consumidores. Soong recompilou dependentes conforme o grafo, e o payload passou pela auditoria ELF e admissão específica por hash. [Grafo Soong](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/Android.bp) · [APEX final](evidencias/023-apex-0004.txt)

### Consumidores do bitmap e prova isolada

Leitura do código-fonte do ART pinado com os quatro patches, restrita ao perfil imposto pelo 0003: SemiSpace, interpretador C++, sem imagem, JIT ou zygote. Todos os consumidores calculam o índice a partir de `heap_begin_`. `SpaceBitmap::Modify` só confere limites com `DCHECK`. Em release, `HasAddress` e o `CHECK_LT` de `SweepWalk` são as únicas recusas. `Heap::MarkAllocStack` chama `Set` direto no bitmap do LOS, sem `HasAddress`, em toda coleta SemiSpace. Com origem zero, essa escrita ficaria cerca de 16 MiB além do backing. O 0004 corrige esse caminho, `HeapBitmap`, `SweepWalk`, `SweepCallback`, `CopyLiveToMarked` e `Walk` ao mesmo tempo. [MarkAllocStack](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/heap.cc#2670) · [Modify](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/accounting/space_bitmap-inl.h#233)

A correção depende de todo objeto grande ficar dentro da arena. `FreeListSpace` e `LargeObjectMapSpace` pedem `low_4gb`, que o `MemMap` do 0002 desvia para a arena. Antes, o LOS cobria o domínio inteiro de referências de 32 bits. Agora cobre a arena inteira, com a mesma sobreposição aos espaços contínuos consultados primeiro. `ReadBarrierTable`, `RegionSpace`, CMC, imagem e compactação homogênea ficam fora do perfil. A card table já usa a arena desde o 0003. `Class.newInstance` trunca o receptor para 32 bits, o que coincide com o codec pela base alinhada a 4 GiB. Nenhum outro consumidor exigiu patch. A lista completa está na evidência.

A prova isolada passou a instanciar os bitmaps do ART pinado com `MemMap` e libbase reais. A arena segue o ciclo `MemMap::Init` e `MemMap::Shutdown`. Os bitmaps vivo e de marcação usam a base e os 4 GiB do construtor patchado. Uma cópia com a origem herdada serve de controle negativo. O ELF exercita `HasAddress`, `Set`, `Test`, `AtomicTestAndSet`, `Walk`, `VisitMarkedRange`, `CopyFrom`, `Clear` e a expressão de limite de `SweepWalk`. Usa a primeira página útil, o início do sweep observado e a última página útil. A geometria herdada recusa os mesmos endereços. O ELF reprodutível tem SHA-256 `2be5176f…`, sem `svc`, `tpidr_el0` ou x18. Seu unwinder vem do libc Bionic original e ele rodou com status 0 e saída idêntica no Android e no Aether. A desmontagem do construtor confirma a base da arena e `0x100000000` nas duas criações. `SweepWalk` depende de `Runtime::Current()` e é exercitado só na APEX. [Evidência](evidencias/023-bitmap-consumidores.txt)

### Recompilação incremental

À época desta etapa, a receita `colab_delta/` derivava byte a byte do export auditado e mantinha seus 233 projetos. Ela restaurava os checkpoints `sources` e `out` do export e aplicava só o 0004 sobre o índice restaurado. O Ninja recompilava a unidade alterada e religava `libart.so`. O bloco de retomada rodou localmente sobre o ART pinado. Árvore limpa, dois patches, três patches e a série completa convergiram para a mesma árvore. Uma edição extra foi recusada. Naquele ponto, a restauração e a build Soong ainda precisavam rodar no Colab; ambas foram concluídas e o payload foi auditado e admitido por hash, conforme a [evidência final da APEX](evidencias/023-apex-0004.txt). As células do Colab separam restauração, grafo, compilação, auditoria e exportação. Elas medem tempo, ações do Ninja e pico de RAM e exigem que as pastas preexistentes do Drive continuem idênticas. [Procedimento](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#recompilação-incremental-com-a-correção-do-bitmap)

A receita configurável em `colab/` substitui os scripts Mainline da raiz e reúne as duas composições em perfis. A identidade dos insumos cobre `build.env`, o perfil, o gerador do manifesto, `sources.lock` e os patches. Ela é separada da versão dos scripts, da configuração operacional e do formato de checkpoint. Jobs, highmem, `GOMAXPROCS`, jobs de sync, compressão, janela e reserva de RAM vêm da linha de comando ou de `--auto`, que considera afinidade de CPU, `/proc/meminfo` e limites do cgroup. Sem opções, os valores são os da receita original. `--dry-run` não grava nada. `pigz` é opcional e mantém o fluxo gzip dos checkpoints. Os aliases aceitam os checkpoints de `colab_delta` (`same`), do export (`prefix`) e das receitas Mainline anteriores, com identidades recalculadas pelo teste. Cada relatório e checkpoint registra receita e configuração efetiva. A restauração em andamento continua com `colab_delta/`, e a adoção ocorre depois dela, pelas células 5 a 10. Os 26 testes da receita passaram no Mac, inclusive o dry-run no bash 3.2. O caminho real ainda não rodou em Linux. A hipótese de que mudar só o paralelismo não reconstrói saídas compatíveis será medida pelo relatório da build. Na sessão de 8 vCPUs e 50 GiB, as duas extrações terminaram com status 2 do GNU tar em OverlayFS, porque o status adiado de diretórios cujo inode mudou não foi aplicado. As validações manuais do usuário encontraram fontes, ART, APEX e manifesto íntegros. A célula 6R preserva a falha, confere cada membro dos checkpoints contra o disco e finaliza os passos interrompidos sem nova restauração. [Restauração interrompida](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#6r-restauração-interrompida-no-overlayfs) [Receita configurável](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#receita-configurável) · [Migração](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#migração-para-a-receita-configurável) · [Evidência](evidencias/023-bitmap-consumidores.txt)

### ProcFS de memória

As duas novas leituras amostram apenas páginas publicadas pelo loader e mapeamentos de posse do convidado. A consulta Mach usa lotes e acontece no primeiro read de cada descritor ou após rewind. As medições sob demanda podem refletir a atividade concorrente entre lotes. O lock preserva a posse durante a amostragem. A seleção de intervalos exclui pilhas Darwin, alocações do supervisor e regiões de adaptação do host. A fixture nativa comparou reserva, toque de páginas, pico amostrado, páginas privadas, liberação e o comportamento de `FIONREAD` nos dois ambientes. [Evidência](evidencias/023-art-sweep-procfs.txt) · [ProcFS do Linux](https://www.kernel.org/doc/html/v6.15/filesystems/proc.html) · [XNU e consulta por faixa](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/vm/vm_user.c)

| Métrica | Escopo no Aether |
| --- | --- |
| `VmSize` | Soma do espaço virtual publicado. Inclui reservas ainda sem backing residente. |
| `VmRSS`, `Rss`, `RssAnon`, `RssFile` | Páginas que Mach indica presentes nos intervalos do convidado, excluídas as fictícias e especulativas. A classificação interna ou externa segue o backing Mach. Código ELF copiado pelo loader aparece como memória interna e uma página de arquivo pode estar no cache do Mach sem corresponder ao RSS baseado em tabelas de páginas do Linux. O perfil não oferece mapeamentos anônimos compartilhados. |
| `VmHWM` | Maior RSS observado pelas leituras, sem sondagem contínua. Picos entre leituras ficam fora da amostra. |
| `Private_Clean` e `Private_Dirty` | Páginas internas da sessão, classificadas pela marca Mach de modificação. Não incluem páginas externas que o Linux pudesse classificar como privadas. |
| `Pss` | O recorte pode reportar o total privado quando a amostra só contém backing interno privado. Com backing externo não há contagem Linux de compartilhamento por página e o campo é omitido. `phys_footprint` e o RSS total da tarefa Darwin incluem outro escopo e não entram nas métricas virtuais. |

O DEX de memória leu ambos os arquivos e emitiu a fase `before`. A tentativa de alocar o array grande entrou em `HeapBitmap::Set`, que só aceita o objeto se `HasAddress` encontrar um bitmap cobrindo o endereço nativo. O log registrou `Invalid object 0x732400c000`, na faixa do LOS alto, consistente com a mesma origem zero verificada diretamente no sweep. Naquele estágio, `live`, `after-gc` e a validação de GC móvel aguardavam a APEX recompilada. A APEX com o 0004 concluiu essas provas e recuperou os 64 MiB do LOS. [HeapBitmap no ART pinado](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/accounting/heap_bitmap-inl.h#66) · [Resultado final](evidencias/023-apex-0004.txt)

### APEX com o 0004

A recompilação incremental no Colab terminou com status 0 nas quatro etapas e gerou a APEX `d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d`. O grafo levou 62 s e a build 141,7 s, com Ninja em 80/80 e 80 entradas novas no `.ninja_log`. O pico de RAM da build foi de 5,80 GiB. O save com pigz levou 81,1 s e a auditoria 31,9 s. Manifesto e seleção são os mesmos do export. Dos 87 arquivos do payload, só `lib64/libart.so` e `lib/libart.so` mudaram. Na ARM64, a única função alterada é o construtor de `DiscontinuousSpace`, que passa a criar os bitmaps com `gAetherHeapBase` e 4 GiB. O ELF ARM32 mudou só no build-id e em 12 imediatos de número de linha de `LogMessage`. O perfil do 0004 é restrito a AArch64, e o ARM32 manteve a geometria original. O único sítio x18 se deslocou em `0x100`, com o mesmo opcode. A admissão acrescentou a nova entrada ao inventário x18 e à tabela de geometria RX/RELRO, sem remover a anterior. [Proveniência, escopo e métricas](evidencias/023-apex-0004.txt)

A fixture `HighHeapBarrierProbe` grava referências depois de cada coleta. Os destinos são campos estáticos no espaço não móvel, campos e arrays de objetos já movidos, `arraycopy` e CAS. Ela confere os valores após cinco coletas, além de identidade e duas `WeakReference`, uma viva e outra limpa. Todas as fixtures também rodam com `-Xgc:SS,preverify,postverify`, que confere todas as referências do heap antes e depois de cada coleta. No SemiSpace sem imagem, a card table é limpa no início de cada coleta, sem consumo pelo rastreamento. A prova mostra que as barreiras executam em endereços da arena e que as referências sobrevivem à cópia. A correção de cada carta não é observável nesse coletor. [semi_space.cc](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/collector/semi_space.cc#177)

| Fixture | Android 15 de referência (ART original, CMC) | Aether no Mac (APEX `d07ebc31…`, SemiSpace) |
| --- | --- | --- |
| Retorno e exceção capturada | `dex: 42`, `NumberFormatException`, status 0 | Mesma saída, `exit_group=0` |
| Exceção propagada | `IllegalStateException` em `DexProbe.java:15`, status 1 | Mesma exceção e frame, `exit_group=1` |
| Nulo, campos, arrays, primitivas, CAS e raízes | Saída esperada, 1 coleta explícita | Mesma saída, 1 coleta móvel, heap verificado |
| Barreiras em cinco coletas | `… 5 GCs = 883942959064647`, 5 coletas | Mesma saída e 5 coletas móveis, heap verificado |
| Objeto grande e recuperação | 64 MiB no LOS, liberados na coleta explícita | Mesmo comportamento, heap verificado |

A primeira execução com a nova APEX pausava cerca de 10 ms em cada coleta SemiSpace. A causa estava no `madvise(MADV_DONTNEED)` do Aether, que consultava a proteção de cada página do from-space. Em 256 MiB, eram 16.384 chamadas `mach_vm_region` e 12,7 ms. A correção faz uma consulta por região, recortada ao intervalo pedido, e preserva as mesmas recusas. Um teste unitário cobre páginas com proteções mistas, zeragem e `ENOMEM`. A pausa explícita mediana caiu para 0,5–0,6 ms.

`art-high-heap-bench.py` alterna dez rodadas de três ambientes com os mesmos DEX e opções. O `android-ss` executa no emulador a mesma `libart` `77b129f6…` com SemiSpace. O ART original recusa SemiSpace e roda com CMC. Medianas de dez execuções:

| Medida | Aether | Android, mesma variante, SS | Android, ART original, CMC |
| --- | ---: | ---: | ---: |
| GCs e tempo total de GC, barreiras | 5 · 2,81 ms | 5 · 1,41 ms | 5 · 1,96 ms |
| Pausa do mutador, barreiras | 2,61 ms | 1,43 ms | 0,10 ms |
| Parede, references | 0,21 s | 0,051 s | 0,050 s |
| Usuário + sistema, references | 0,12 + 0,08 s | 0,045 + 0,006 s | 0,043 + 0,006 s |
| Heap Java antes → vivo → após GC | 0,90 → 67,7 → 0,61 MB | 0,90 → 67,7 → 0,61 MB | 0,95 → 67,8 → 0,63 MB |
| RssAnon antes → vivo → após GC | 24,0 → 87,7 → 23,7 MiB | 5,1 → 69,6 → 5,3 MiB | 5,8 → 69,7 → 6,1 MiB |
| RSS máximo, memory | 173,8 MiB (processo do host) | 97,6 MiB | 99,7 MiB |
| Footprint de pico, memory | 157,6 MiB | — | — |

Contagem de coletas, tempo de GC, pausa e heap Java são comparáveis entre o Aether e o `android-ss`. As pausas do Aether ficaram 1,7 a 1,9 vez as do Android com o mesmo binário. O CMC é concorrente e serve de ordem de grandeza. Os tempos do Aether cobrem o processo do host, inclusive preparo do runner, loader, mediação de syscalls e o trace do runner. O RssAnon do Aether inclui as cópias dos segmentos ELF feitas pelo loader, que no Android são páginas de arquivo. A recuperação é equivalente nos três ambientes: os 64 MiB voltam e o RssAnon retorna ao patamar anterior com variação menor que 0,3 MiB.

O trace do runner custa cerca de 50 ms por execução, medido numa build temporária sem trace. Das cerca de 20,7 mil syscalls mediadas em `references`, 17.163 são `clock_gettime`. No Android, elas passam pelo vDSO sem entrar no kernel. A hipótese de que essa mediação explique a maior parte da diferença restante de cerca de 60 ms ainda não foi medida isoladamente. A AET-019 validou só a consulta do relógio de CPU do processo, e os relógios dessas chamadas ainda não foram identificados. O [ADR 014](../docs/decisions/decisoes.md#adr-014--mediação-localizada-de-syscalls-linux) prevê revisão diante de outra operação observada. A investigação fica na [AET-096](096-clock-gettime.md). Sob pressão de memória do host, o compressor do macOS reduziu o RssAnon de algumas execuções, em correlação com os picos de compressão do sistema. As medianas não foram afetadas. [Amostras brutas](evidencias/023-apex-0004-amostras.jsonl)

O relatório de métricas do Colab contou 3 ações porque o padrão não aceitava a estimativa de tempo que o Soong acrescenta ao progresso. `colab/metrics.py` foi corrigido, e o log real agora resulta em 80 ações. A célula 6R.4 removia `state/graph.sha256` antes da comparação final do `out`, o que causava uma divergência fatal artificial. A célula agora exclui só esse arquivo, depois de conferir a cópia preservada. A recuperação conferiu 59.502 membros do `out` e 337.699 das fontes, além de 235/235 projetos e da árvore do ART. A comparação usa metadados e não conteúdo. Os 235 índices Git foram tolerados sem conferência de conteúdo. [Recuperação e limites](evidencias/023-apex-0004.txt) · [COLAB.md](../tests/fixtures/dex-probe/art_high_heap/COLAB.md#6r4-finalizar-a-restauração-interrompida)

### Reproduzir o recorte

Com o Android de referência ativo e `debugfs` de e2fsprogs disponível, a partir da raiz do repositório:

```sh
tests/differential/art-reference.sh
tests/differential/art-reference.sh references
tests/differential/art-reference.sh memory
tests/differential/art-reference.sh barriers
tests/differential/art-procfs.sh
tests/differential/art-procfs.sh memory
tests/differential/art-reference-component.sh
python3 tests/differential/art-assets.py
python3 tests/differential/art-high-heap-apex.py /caminho/Aether-ART-HighHeap-delta.zip --run --compare
python3 tests/differential/art-high-heap-bench.py --rounds 10
```

O roteiro reextrai o payload da APEX pinada para uma árvore temporária, confronta hashes e ELF e prepara um snapshot distinto dos artefatos originais. `--debugfs` aceita o caminho do executável quando ele fica fora do PATH. `--compare` compara saída, exceção, frame e término do DexProbe com o controle Android. Também confere a saída gerenciada, as coletas explícitas, a recuperação do LOS e as execuções com o heap verificado. `art-high-heap-bench.py` publica a variante no emulador, confere seus hashes e grava as amostras em `target/differential/art/high-heap-bench`. O JSON de auditoria, os status e as saídas integrais ficam em `target/differential/art/high-heap-apex`.

Para reproduzir a captura da APEX original com símbolos do driver e breakpoints de hardware:

```sh
cargo test --locked --test differential --no-default-features --no-run
# Use o caminho Executable do teste differential impresso pelo Cargo.
xcrun lldb -b /caminho/do/differential \
    -o 'command script import tests/differential/host/art_sweep.py' \
    -o 'script art_sweep.observe(lldb.debugger)'
```

### Regressão

Antes da integração de ProcFS e threads, `tests/verify.sh --android` passou com 131/131 testes convencionais, 72/72 classificações esperadas e 11/11 verificações de segurança. A comparação com a baseline conservou hashes estáveis, resultados, regiões e liberação dos 72 casos. A prova do componente recompilado retornou 42 nos dois ambientes com o mesmo ELF, incluindo referência compactada, poison, forwarding, CAS e recuperação de páginas. [Resultados](evidencias/023-art-high-heap-apex.txt) · [Baseline diferencial](../tests/differential/resultados/m03-native-android15-16k.json)

Depois da integração, a mesma verificação passou com 132/132 testes, 72/72 classificações e 11/11 verificações de segurança. Os registros diferenciais anteriores mantiveram hashes, saídas, resultados e liberação. [Regressão da integração](evidencias/023-art-procfs-threads.txt)

Com ProcFS de memória, a prova ampliada do bitmap e a receita incremental, `tests/verify.sh --android` passou em 6 dez. 2026. Foram 132/132 testes convencionais, 72/72 casos na classificação esperada e 11/11 verificações de segurança. Os indicadores diferenciais ficaram iguais: 61/72 equivalentes e 51/55 no recorte suportado. `tests/differential/art-reference-component.sh` passou nos dois ambientes com as provas `fb513b7b…` e `2be5176f…`.

Com a APEX `d07ebc31…`, `tests/verify.sh --android` passou em 6 dez. 2026. Foram 133/133 testes convencionais, com o novo teste de `madvise`, e 30/30 testes da receita. Também passaram 72/72 casos na classificação esperada e 11/11 verificações de segurança. Os indicadores diferenciais ficaram iguais: 61/72 equivalentes e 51/55 no recorte suportado. [Resultado diferencial](../tests/differential/resultados/aet-023-apex-0004.json) · [Evidência](evidencias/023-apex-0004.txt)

## Diferencial de resolução e fechamento do M03

Em 7 dez. 2026, o mesmo DEX de SHA-256 `d2408e5a012203da66a3a1d7ad7746332f8e53a228fa2641c19ea1750b628bd4` passou no Aether e no Android 15 ARM64 de 16 KiB com a mesma APEX 0004, SemiSpace e interpretação. A chamada a um método presente retornou 42 antes e depois de `NoSuchMethodError` provocado por um método removido da definição de runtime. O processo saiu com 0. Em outro processo, `Class.forName` de classe ausente deixou escapar `ClassNotFoundException` com o nome da classe e saída 1. Com a cobertura anterior de retorno, exceções e memória, essa evidência satisfaz a pendência formal do M03. [Harness](../tests/differential/managed-probes.py) · [Evidência](evidencias/023-025-managed.tsv)
