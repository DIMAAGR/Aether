# AET-024 — Comparar uma rota alternativa para ART ou DEX

**Estado** — Concluída em 6 dez. 2026. A arena, o componente diferencial e a APEX com os patches 0001 a 0004 comprovaram a rota de heap alto no perfil interpretado. A decisão está consolidada no [ADR 015](../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art). A rota provisionada segue independente e opcional.

**Dependências** — [AET-022](022-artefatos-art.md). Ativada pelo mapeamento baixo pedido pelo ART original na [AET-023](023-dex-interpretado.md).

## Reprodução e resultado

A mesma prova ARM64 solicitou uma página a `0x14000000` no Android e no macOS. O Linux de referência mapeou esse endereço e a prova gravou e leu 42. No Mac, Mach VM fixo devolveu `KERN_INVALID_ADDRESS`, POSIX fixo devolveu `ENOMEM` e o mapeamento por preferência devolveu um endereço acima de 4 GiB. O Mach-O de controle com `__PAGEZERO` reduzido passou a verificação da assinatura local e terminou por SIGKILL antes de `main`, inclusive com deployment target macOS 12. [Saída da prova](evidencias/024-low4g.txt) · [Regra de admissão do XNU](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/mach_loader.c#L895-L904)

O ART armazena referências de heap como 32 bits e as reconstrói sem somar uma base de heap. Substituir a região baixa por uma região alta perderia os bits superiores da referência. O código do coletor exige endereços baixos ao criar seu espaço de objetos. [Representação da referência no ART](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/mirror/object_reference.h#99) · [Heap do ART](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/gc/heap.cc#580)

| Alternativa | Resultado ou custo demonstrável |
| --- | --- |
| Alterar apenas a colocação do mapeamento ou o `__PAGEZERO` do runner | A prova fixa e por preferência mediu a restrição no processo nativo. O kernel também recusou o Mach-O de controle com `__PAGEZERO` reduzido. |
| Trocar o coletor pela opção original `-Xgc:SS` | O mesmo `dalvikvm64` na referência original recusou essa seleção, exigindo CMC. O layout de referências continua sendo um contrato do runtime. |
| Portar o ART para Mach-O | O mesmo layout de referências encontraria o limite de endereços do XNU. Uma variante de heap com base alta ou referências mais largas exigiria mudanças coordenadas no GC, no interpretador, nos caminhos ARM64 e na validação de JNI. Isso muda os componentes originais da prova e requer outra decisão. |
| Executar outro ambiente ou traduzir o código | Um processo Linux possui o espaço baixo observado. Transferir a execução para esse ambiente muda a premissa de execução nativa ARM64 no macOS. Um tradutor de referências também muda o caminho quente e exige nova validação da ABI e de JNI. |

## Layout oficial no macOS 27

O Wine integrou a MR !12716. O loader ARM64 é um `.app` assinado. A configuração emite `-segalign,0x4000`, `-pagezero_size,0x200000000`, `-no_fixup_chains` e, se aceito pelo linker, `-x86_64_layout_emulation`. O loader lê o tamanho de `__PAGEZERO` do próprio Mach-O e usa `mmap` fixo com `PROT_NONE` e `MAP_NORESERVE` para reservar a faixa antes de atribuí-la ao runtime Windows. O Wine ativa páginas de 4 KiB em uma etapa distinta. A prova Aether usa 16 KiB e se restringe aos 64 MiB do ART. [Commit do layout](https://github.com/wine-mirror/wine/commit/c76ef55eb52f151c611d43965be50b9bc9bf20c5) · [Build e assinatura](https://github.com/wine-mirror/wine/commit/e973273c0c9ff60b65b60fa1279a3f7f3de87b88) · [Discussão pós-merge](https://list.winehq.org/hyperkitty/list/wine-gitlab@list.winehq.org/thread/G4BNGVAXXQ5AJ6NZDZ2FT37DOE2TT7KY/)

No M3 com macOS 27.0 (26A428), SDK 27, ARM64 nativo, páginas de 16 KiB e SIP ativo, as quatro flags emitiram `__PAGEZERO` de 8 GiB e o cache do dyld apareceu acima dessa faixa. O executável convencional, com `__PAGEZERO` de 4 GiB, carregou o cache abaixo de 8 GiB, fora do intervalo do heap. Ambos os controles ad hoc iniciaram e recusaram o `MAP_FIXED` em `0x10000000` com `ENOMEM`. Em endereço alto, o controle de 64 MiB verificou leitura e escrita nas 4.096 páginas, proteção efetiva `RW → R → RW` via Mach VM e ausência de mapeamento após a liberação. [Saída da prova](evidencias/024-layout-macos.txt) · [Fixture](../tests/fixtures/dex-probe/layout_macos.c)

O teste provisionado exige o mesmo intervalo `0x10000000–0x13ffffff`, as mesmas verificações de proteção e liberação, e ausência de sobreposição com o cache observado. Ele registra separadamente a resposta ao pedido por endereço preferido que o ART fez. O host tem zero identidades válidas em `security find-identity -p codesigning` e nenhum dos 20 perfis locais examinados autoriza a capacidade. [Procedimento e reprodução](../docs/research/art-layout-macos.md)

## Estratégia sem provisionamento

Uma prova Mach-O nativa reservou 4 GiB alinhados em endereços altos sem elevar a residência da arena na reserva. Comparou `ADD`, `ORR` imediato, `UXTW` fundido no acesso, reconstrução anulável e stubs especializados contra ponteiros nativos. A suíte faz leitura e escrita, verifica zero e CAS com 32 threads, quatro faltas em filhos, fragmentação com desalocação e reutilização parciais e uma movimentação modelada de objetos. Cada caso de pressão tem soma de verificação independente. [Baseline permanente de CPU e memória](../docs/engineering/baseline-heap-art.md)

O orçamento de memória considera endereço virtual, páginas graváveis, residência, footprint, picos, páginas privadas modificadas, fragmentação, stubs e metadados próprios. Os volumes de 16 KiB a 512 MiB verificam que páginas graváveis começam sem backing residente e que a recuperação retira a residência e o estado modificado da região. A prova Android mediu o ART original antes, durante e depois de coletar um array de 64 MiB. A prova Mac usa um modelo de GC e fica registrada separadamente. [Medições](../docs/engineering/baseline-heap-art.md)

## Decisão

Priorizar uma variante **Android ELF do ART pinado**, mantendo Bionic e a ABI Android na fronteira. As cargas de inteiro e referência podem ter o mesmo opcode no binário original, e há fronteiras em GC e JNI que exigem informação de tipo. Usar base em registrador local com `ADD ... UXTW` como referência e fundir o acesso quando o formato permitir. O caminho de `ORR` fica condicionado a uma base representável e disponível. Reservar reescrita binária para sites com operandos, bytes e estado auditados. A rota Wine permanece independente e opcional. A investigação de páginas de 4 KiB continua na AET-061. [Pesquisa e critérios](../docs/research/art-high-heap.md) · [ADR 015](../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art) · [AET-061](061-compatibilidade-4k.md)

A rota provisionada inspirada no Wine continua independente e opcional. Ela reabre se houver identidade de assinatura e perfil Apple que autorizem a capacidade, e então exige os 64 MiB abaixo de 4 GiB, proteção, liberação e ausência de conflito com o dyld. Nenhuma tarefa depende dela. [Procedimento](../docs/research/art-layout-macos.md)

## Critérios de conclusão

- [x] Comparar as alternativas com evidência local. O Mac recusou o intervalo baixo, o ART original recusou `-Xgc:SS`, e porto, tradução e outro ambiente ficaram com custo registrado. [Prova do intervalo baixo](evidencias/024-low4g.txt) · [Layout do macOS 27](evidencias/024-layout-macos.txt)
- [x] Demonstrar a arena alta e medir CPU e memória das formas do codec. [Baseline da arena](../docs/engineering/baseline-heap-art.md)
- [x] Provar o codec e a arena no mesmo ELF no Aether e no Android de referência. [Componente](evidencias/023-art-high-heap-component.txt)
- [x] Materializar e auditar a APEX coerente com os patches 0001 a 0004: proveniência, ELF compatíveis com 16 KiB, sem W+X e admissão por hash. [APEX com o 0004](evidencias/023-apex-0004.txt)
- [x] Retomar a AET-023 com DEX real. Retorno, exceções, raízes, barreiras, GC móvel com heap verificado e recuperação de objeto grande equivalem ao Android. [AET-023](023-dex-interpretado.md#apex-com-o-0004)
- [x] Medir novamente CPU, memória e GC com DEX real contra a mesma variante e o ART original no emulador. [Medição comparativa](evidencias/023-apex-0004.txt) · [Amostras](evidencias/023-apex-0004-amostras.jsonl)

Os benchmarks não foram repetidos nesta revisão. Os números abaixo vêm das execuções registradas na AET-023.

## Resultado da integração

- **Binários coerentes:** APEX `d07ebc31…`. Em relação à APEX anterior, só os dois `libart.so` mudaram.
- **Codec:** slots de 32 bits com offset em bytes e base do processo definida pela reserva. O decoder compilado carrega a base e aplica `ADD … UXTW` com seleção de nulo. Nenhum registrador fica reservado. Pela leitura dos patches, a base é global do processo, e eles não acrescentam estado por thread. Essa parte não foi medida em separado. Os metadados da arena são um bitset estático de 262.144 páginas (32 KiB) e um mutex usado só em `mmap` e `munmap`.
- **Código:** o segmento RX do `libart.so` da variante tem 7.969.152 bytes, contra 8.108.688 no original da AET-022, uma diferença de −1,7%. As builds são distintas (receita Colab e pré-compilado da referência), então a diferença não se atribui só aos patches. O 0004 acrescentou 0x100 bytes ao `.text`.
- **CPU no Android:** o tempo de usuário da variante (`android-ss`) foi 0,045 s em `references` e 0,050 s em `barriers`, contra 0,043 s e 0,051 s do original (`android-cmc`). Como os coletores diferem, a comparação não isola o codec.
- **Memória:** heap Java por fase e recuperação dos 64 MiB iguais nos três ambientes. O RssAnon maior no Aether vem das cópias do loader ([AET-101](101-segmentos-compartilhados.md)).
- **GC:** mesmo número de coletas que a variante no emulador, com pausas 1,7 a 1,9 vez maiores no Aether. O tempo excedente do processo inclui o trace e o `clock_gettime` mediado ([AET-095](095-trace-configuravel.md), [AET-096](096-clock-gettime.md)). A diferença de pausa ainda não tem causa atribuída. Se a [AET-102](102-sincronizacao-e-codec.md) a atribuir ao codec, aplica-se a condição de revisão do ADR 015.

## Limites atuais

| Área | Limite | Onde continua |
| --- | --- | --- |
| Perfil | Só o interpretador C++ (`-Xint`), sem Nterp. O 0003 recusa inicializar com JIT, dex2oat de imagem, callbacks de compilador ou zygote. | — |
| JIT | Não suportado na variante. Código gerado teria de emitir o codec e respeitar W^X. | [AET-026](026-jit-memoria-executavel.md) |
| AOT e imagem de boot | `CHECK(boot_image_spaces_.empty())`. Código oat e imagens com a convenção de endereços baixos não são aceitos, e nenhum caminho de imagem foi validado. | Decisão própria antes de ampliar o recorte |
| JNI | A inicialização exercita os caminhos JNI internos, e o 0001 converte `ObjPtr` com cookie. Chamada de Java para C, referências locais e globais e callbacks não foram provados com a variante. | [AET-025](025-jni-minimo.md) |
| Card table | Cobre `[base + 16 KiB, base + 4 GiB − 16 KiB)`. O SemiSpace não consome cartões, então a correção das marcas não é observável. `verify_missing_card_marks_` é fixo em false. | Coletores que consumam cartões |
| Coletores | Só SemiSpace (`CHECK_EQ` no 0003). CMC, que é o padrão do Android 15, CC, CMS, GSS, mod-union table e remembered sets não foram validados. O ART original recusa SemiSpace, então a comparação com o mesmo coletor usa a variante no emulador. | Decisão própria antes de outro coletor |
| ARM32 | Sem mudança semântica: o heap alto exige `__aarch64__`. | — |
| Desempenho | Pausas 1,7 a 1,9 vez as do `android-ss`. O custo do codec no interpretador não foi isolado. | [Trilha AET-095 a AET-102](README.md#desempenho-do-runner-e-do-art) |
