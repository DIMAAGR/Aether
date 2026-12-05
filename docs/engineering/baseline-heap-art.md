# Baseline de CPU e memória da arena de heap

Esta baseline permanente da AET-024 vale para a arena de prova. Execute-a ao modificar a arena, o layout de referências ou a publicação de adaptações da AET-024. A [baseline M00](baseline-m00.md) e os indicadores diferenciais permanecem aplicáveis. Alterações de cobertura ou dos oráculos exigem revisão documentada. Números de desempenho são referências por máquina e toolchain. Uma comparação de regressão deve repetir as medições em condições comparáveis. [AET-024](../../tasks/024-alternativas-art.md) · [Decisão e limites](../research/art-high-heap.md)

```sh
tests/differential/art-high-heap.sh
tests/differential/art-reference.sh memory
tests/verify.sh --android
```

No Mac, o script confirma ARM64 nativo, páginas de 16 KiB, SIP ativo e assinatura ad hoc sem entitlements. Compila com Apple Clang 21.0.0, SDK 27, `-O3 -march=armv8.2-a+lse`. Os processos próprios verificam checksum, coberturas e saídas. O Android de referência usa os hashes pinados de `dalvikvm64` e `libart.so` com CMC, `-Xint`, sem JIT e sem imagem de boot. A fixture de memória tem DEX próprio. A verificação do `DexProbe` histórico conserva seu SHA-256 e os controles de DEX e exceção.

## Controles permanentes

| Caso | Oráculo |
| --- | --- |
| Reserva e liberação | 4 GiB alinhados e inicialmente sem páginas residentes privadas. Guardas nas extremidades e endereço superior a 4 GiB. Cada região deixa de pertencer ao processo após a liberação. O harness verifica o encerramento dos dois processos. |
| Proteção efetiva | Mach VM confirma `RW → R → RW` no backing inicial. A arena tem máximo RW. Filhos descartáveis tentam ler e escrever guardas, escrever em R e executar uma página NX. O build macOS `26A428` observou `SIGBUS` nos quatro. |
| Dados, nulo e atomics | Leitura e escrita por `UXTW`, offset acima de 2 GiB exercitado, round-trip, zero para nulo, CAS de 32 bits e 640.000 incrementos sem perda com 32 threads. |
| Fragmentação e propriedade | 16.000 operações determinísticas num conjunto de 2.048 páginas. Cada passo verifica a posse e preserva vizinhos. Reutilização confirma zeragem e a recuperação final remove o backing preservando a reserva. |
| Modelo de coleta | Move um objeto próprio e verifica raízes, forwarding, cartões, referências envenenadas, barreiras e nulo. O volume antigo perde sua página residente ao ser recuperado. |
| Publicação localizada | Uma palavra da cópia própria muda para um desvio direto. Verificar bytes esperados, `RW → RX`, retorno, integridade da origem e liberação. |
| Memória por volume | 16 KiB, 1, 8, 64, 256 e 512 MiB. Observar `reserved`, `writable`, `touched` e `reclaimed`. Validar todos os valores gravados, presença de páginas privadas após escrita e zero páginas da região após recuperar. |
| CPU e concorrência | Comparar cada estratégia aplicável, com conjunto de trabalho e contagem de threads declarados. Checksum calculado a partir da permutação conhecida, inclusive a soma dos 12 acumuladores vivos do teste de pressão. Nove amostras por cenário. |

## Medição

As amostras de CPU usam anéis pseudoaleatórios de nós de 16 bytes. Cada nó inclui o offset compacto e o ponteiro nativo em campos adjacentes. O modo dependente caminha em um anel. O independente usa quatro cadeias. A varredura de cache cobre 16 KiB, 256 KiB, 1 MiB, 8 MiB, 64 MiB e 256 MiB. A concorrência de 2, 4, 8, 16 e 32 threads usa 1 MiB compartilhado em leitura. A janela de concorrência inclui a liberação das threads e termina na última conclusão do corpo ARM64. Criação, preenchimento, instrumentação de memória e `join` ficam fora da janela. O teste de pressão mantém 12 GPRs adicionais vivos e mede um controle com uma escrita e uma leitura extra na pilha por iteração. Ns/acesso é tempo de parede dividido pelo número de operações, com vazão agregada no caso concorrente.

`TASK_VM_INFO` mede `virtual_size`, `resident_size`, `phys_footprint`, picos do processo e número de regiões. `VM_REGION_EXTENDED_INFO` mede páginas residentes e modificadas de regiões privadas. `writable_bytes` indica bytes habilitados para escrita pelo host. O backing efetivamente materializado é observado separadamente após tocar cada página. O tamanho virtual do processo inclui regiões alheias à arena. O footprint inclui memória cobrada ao processo além da residência observada. [Contadores da tarefa](https://github.com/apple/darwin-xnu/blob/main/osfmk/mach/task_info.h#L345) · [Contadores de região](https://github.com/apple/darwin-xnu/blob/main/osfmk/mach/vm_region.h#L150)

A representação da fixture usa 4 bytes por slot comprimido e 8 por ponteiro nativo. O nó de benchmark mede 16 bytes e tem os dois campos para manter o mesmo conjunto de dados. O stub próprio usa 8 bytes de instruções e 16 bytes de inventário lógico. A publicação ocupou uma página privada de 16 KiB, devolvida após `munmap`. A seção de stubs dos benchmarks ocupa 96 bytes. Os números por thread vêm de `pthread_get_stacksize_np`, de deltas de residência e de footprint entre a espera no início e a junção. Medidas por objeto, thread e stub do ART continuam condicionadas à execução real do runtime.

## Primeira medição no M3

macOS 27.0 (`26A428`), Mac15,12, oito núcleos, 8 GiB de RAM, páginas de 16 KiB. Foram 1.413 medições de CPU e 49 amostras de memória. As bases observadas foram 448, 452 e 456 GiB. A reserva principal elevou `virtual_size` de 500.511.490.048 para 504.806.457.344 bytes. RSS e footprint continuaram em 1.605.632 e 1.147.288 bytes, respectivamente. [Amostras brutas](../../tasks/evidencias/024-arena-macos.tsv) · [Quartis por perfil](../../tasks/evidencias/024-arena-timings.tsv)

| Volume habilitado e tocado | Páginas privadas modificadas após toque | Páginas residentes após recuperar | Footprint do processo após toque → recuperar (MiB) |
| --- | ---: | ---: | ---: |
| 16 KiB | 1 | 0 | 65,19 → 65,16 |
| 1 MiB | 64 | 0 | 66,17 → 65,16 |
| 8 MiB | 512 | 0 | 73,17 → 65,16 |
| 64 MiB | 4.096 | 0 | 129,20 → 65,16 |
| 256 MiB | 16.384 | 0 | 321,30 → 65,16 |
| 512 MiB | 29.222 | 0 | 577,42 → 65,16 |

O processo escreveu e conferiu as 32.768 páginas do volume de 512 MiB. A amostra de residência observou 29.222 páginas privadas modificadas. O pico global reportado ao final foi de 528,20 MiB residentes e 577,42 MiB de footprint. Depois da liberação da arena principal, o contador do processo ainda reportou 17,31 MiB de footprint. A consulta Mach confirmou que a janela inteira estava livre, e o processo saiu com status 0. [Amostras brutas](../../tasks/evidencias/024-arena-macos.tsv)

A fragmentação gerou 6.671 alocações, 9.329 liberações, 3.341 delas parciais, e 13.500 reutilizações de páginas. Ao final da sequência, 893 páginas livres formavam 387 intervalos, o maior de 13 páginas. A recuperação conjunta zerou a residência da área de 32 MiB. O modelo usou 10.240 bytes de metadados, cinco bytes por página da área. A coleta modelada também liberou a página antiga e leu `42` no objeto movido. [Amostras brutas](../../tasks/evidencias/024-arena-macos.tsv)

Na prova de 32 threads, as pilhas somaram 16,38 MiB virtuais. O footprint cresceu 0,52 MiB enquanto os workers aguardavam e voltou ao valor anterior após `join`. O harness mantém 24 bytes de metadados por worker e 152 compartilhados. A seção `__text` completa da fixture mediu 19.636 bytes. O stub de publicação dinâmica acrescentou uma página residente enquanto ativo. [Amostras brutas](../../tasks/evidencias/024-arena-macos.tsv)

Valores p50 em ns por acesso na base de 448 GiB.

| Perfil | Nativo | UXTW fundido | ADD | ORR | Nulável | Stub |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 KiB, dependentes | 1,101 | 1,125 | 1,545 | 1,530 | 1,934 | 1,093 |
| 16 KiB, independentes | 0,270 | 0,271 | 0,368 | 0,367 | 0,471 | 0,604 |
| 8 MiB, dependentes | 7,726 | 7,842 | 8,286 | 8,381 | 8,677 | 7,445 |
| 256 MiB, dependentes | 103,482 | 105,503 | 105,843 | 104,673 | 105,662 | 105,566 |
| 1 MiB, 4 threads | 0,422 | 0,431 | 0,453 | 0,466 | 0,480 | 0,450 |
| 1 MiB, 32 threads | 0,335 | 0,352 | 0,361 | 0,339 | 0,362 | 0,327 |
| 256 KiB, pressão de registradores | 1,024 | 1,006 | 1,140 | 1,142 | 1,264 | 1,019 |

No perfil independente de 16 KiB, a forma fundida ficou a 0,001 ns/acesso da mediana nativa. `ADD` e `ORR` mediram custos semelhantes. O stub teve custo visível nesse perfil e seu resultado variou com a localidade. A variante de pressão com spill deliberado registrou 1,035 ns/acesso. Use os quartis e amostras por cenário para avaliar oscilações. Esses laços não exercitam código de GC ou o conjunto de instruções do ART. [Quartis](../../tasks/evidencias/024-arena-timings.tsv)

## Referência Android

O ART original executou `ArtMemoryProbe` no Android de 16 KiB. Com o array de 64 MiB vivo, o RSS passou de 36.272 para 102.064 KiB. Depois de `System.gc()`, voltou para 36.928 KiB. Páginas privadas modificadas passaram de 6.224 para 71.552 KiB e voltaram para 6.016 KiB. O VMSize permaneceu em 14.289.456 KiB e o pico de RSS permaneceu em 102.064 KiB. O CMC registrou liberação de 64 MiB nos espaços de objetos grandes. Esses dados medem o processo ART completo no Android. O teste Mach-O mede a arena própria no Mac. [Hashes, contadores e coleta](../../tasks/evidencias/024-android-art-memory.txt)

## Comparação com as baselines do Aether

O Native Probe do APK histórico retornou 42 pelo runner local. O controle com `/usr/bin/time -l` informou RSS máximo de 2.736.128 bytes e footprint de pico de 1.294.744 bytes. Esse controle executa uma chamada ARM64 curta. As métricas da arena incluem os workloads de memória e threads registrados acima. [Controle do M00](../../tasks/evidencias/024-native-probe-memory.txt)

`tests/verify.sh --android` passou com 131 testes convencionais, 72 classificações esperadas, 61 resultados equivalentes e 11/11 políticas de segurança. Os cinco indicadores e os registros dos 72 casos permaneceram equivalentes ao M03 anterior, desconsiderando o digest dependente de ASLR e os tempos de `entry_bionic`. `art-macos.sh` confirmou os mesmos controles no Android e o mesmo bloqueio no runner Mac convencional. [Diferencial anterior](../../tests/differential/resultados/m03-native-android15-16k.json) · [Fronteira da AET-023](../../tests/differential/resultados/aet-023-art-heap.json)
