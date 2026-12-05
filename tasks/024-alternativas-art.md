# AET-024 — Comparar uma rota alternativa para ART ou DEX

**Estado** — Em andamento. A baseline da arena e a prova diferencial do componente do ART foram verificadas. A execução de DEX no Mac aguarda a build Soong da APEX completa.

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

## Decisão e pendências

Priorizar uma variante **Android ELF do ART pinado**, mantendo Bionic e a ABI Android na fronteira. As cargas de inteiro e referência podem ter o mesmo opcode no binário original, e há fronteiras em GC e JNI que exigem informação de tipo. Usar base em registrador local com `ADD ... UXTW` como referência e fundir o acesso quando o formato permitir. O caminho de `ORR` fica condicionado a uma base representável e disponível. Reservar reescrita binária para sites com operandos, bytes e estado auditados. A rota Wine permanece independente e opcional. A investigação de páginas de 4 KiB continua na AET-061. [Pesquisa e critérios](../docs/research/art-high-heap.md) · [ADR 015](../docs/decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art) · [AET-061](061-compatibilidade-4k.md)

A integração iniciou com três patches e um ELF de componente comparado nos dois ambientes. A conclusão exige materializar e testar a APEX coerente, retomar a AET-023 e medir novamente CPU, memória e GC com DEX real. A prova do componente tem relatório diferencial próprio. [AET-023](023-dex-interpretado.md) · [Evidência do componente](evidencias/023-art-high-heap-component.txt)
