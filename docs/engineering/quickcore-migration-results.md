# Migração arquitetural do QuickCore

Revisão de código `f5d4a0d`. O trabalho aplica o ADR 017 aos cinco pilares físicos, com composição estática e preservação das entradas públicas. As provas comparam a origem `577c10c`, o aceite da AET-108 `de3b2a4` e a revisão final. [ADR 017](../decisions/decisoes.md#adr-017--cinco-pilares-e-fronteiras-do-quickcore) · [Plano e contratos](../research/architecture-migration.md)

| Revisão | Arquivos em src |
| --- | ---: |
| `577c10c` | 79 |
| `de3b2a4` | 90 |
| `f5d4a0d` | 121 |

## Tarefas

- [AET-104 — Fixar a ABI e o ciclo de vida do worker](../../tasks/104-contratos-origem-worker.md)
- [AET-105 — Materializar interfaces e platforms](../../tasks/105-pilares-fisicos.md)
- [AET-106 — Encapsular os contratos de supervisão e diagnóstico](../../tasks/106-contratos-supervisao-diagnostico.md)
- [AET-107 — Separar responsabilidades do loader e do runner](../../tasks/107-estrutura-loader-runner.md)
- [AET-108 — Separar entrada de processo e tipar o offset da imagem](../../tasks/108-entrada-processo-offset.md)
- [AET-109 — Organizar posse, autorização e observação da memória](../../tasks/109-ownership-memoria-observacao.md)
- [AET-110 — Organizar handlers e recursos Linux](../../tasks/110-responsabilidades-linux.md)
- [AET-111 — Isolar a projeção Darwin e o dono da reserva](../../tasks/111-contexto-sinais-vm.md)
- [AET-112 — Separar estaticamente a integração ARM64/Linux](../../tasks/112-integracao-estatica-arm64.md)
- [AET-113 — Compor o bootstrap do worker no QuickCore](../../tasks/113-composicao-worker.md)
- [AET-114 — Organizar o codec ZIP e o pacote Android](../../tasks/114-estrutura-zip-pacote.md)

## Contratos e regressão

A arquitetura anterior já continha as operações concretas. A implementação final isola o invólucro da CLI, os fundamentos e a composição, os subsistemas, as capacidades Darwin e os codecs e algoritmos genéricos. A autorização Linux, a reserva Darwin e o estado da thread continuam em seus donos. O worker apenas coordena os recursos na entrada, acopla TLS e aplica a política de término. A syscall continua ligada diretamente ao destino Linux.

A inspeção de dependências conferiu Shared, a fronteira Rust de Platforms, o acesso ao contexto Darwin, a localização da CLI e a ausência de dependência dos subsistemas no coordenador. A montagem ARM64 tem uma dependência estática explícita nos símbolos Linux. Os vínculos de Rust, Assembly e fixtures foram conferidos por compilação e execução nos perfis convencional e experimental.

A bateria aprovou M00, 134 e 140 testes convencionais e experimentais, 30 testes da receita ART, 100 rodadas consecutivas por perfil, 72 casos diferenciais por perfil com 11 controles de segurança e a matriz do APEX 0004. Conservou a referência DEX, referências comprimidas, barreiras, GC, verificação do heap, recuperação de 64 MiB, ProcFS, Bionic, TLS, sinais e sincronização. A ABI conservou 20 símbolos e os cinco quadros. A API pública teve 491 declarações comparadas nos dois perfis. [Execuções e comparação consolidada](../../tasks/evidencias/114-validacoes.tsv) · [Assinaturas dos quadros](../../tasks/evidencias/104-quadros-arm64.tsv)

## Desempenho e memória

As janelas de TLS, a transição ARM64 e a carga do intérprete medem operações distintas. A AET-111 registrou o retorno do handler em comparação alternada, com dispersão suficiente para impedir estimar o custo isolado da indireção. O p95 de liberação variou entre as séries. Os pares de 16 KiB da AET-111 mantiveram a mediana das diferenças de p95 dentro da dispersão entre controles. [Retorno do handler](../../tasks/evidencias/111-retorno-sinal-resumo.tsv) · [Liberação pareada](../../tasks/evidencias/111-liberacao-pareada.tsv)

| Revisão | ARM64 ELF / Mach-O p50 | TLS janela p50 (ns) | TLS dependente p50 (ns) |
| --- | ---: | ---: | ---: |
| `577c10c` | 100.02% | 14.00 | 1.93 |
| `de3b2a4` | 100.08% | 15.40 | 2.13 |
| `f5d4a0d` | 99.92% | 13.60 | 1.91 |

| Comparação pareada | Métrica | Unidade | Controle p50 / p95 | Final p50 / p95 |
| --- | --- | --- | ---: | ---: |
| origem | ARM64 ELF/Mach-O | % | 99.91 / 102.27 | 99.95 / 101.61 |
| origem | Bionic carga TLV | ns | 2505854.50 / 2877291.00 | 2453167.00 / 5768959.00 |
| origem | Bionic execução TLV | ns | 5396583.50 / 6276500.00 | 5517750.00 / 12821625.00 |
| origem | Bionic RSS TLV | bytes | 13484032.00 / 13582336.00 | 13541376.00 / 13975552.00 |
| offset | ARM64 ELF/Mach-O | % | 99.97 / 106.63 | 100.01 / 113.10 |
| offset | Bionic carga TLV | ns | 2560312.50 / 3290750.00 | 2462708.00 / 4779250.00 |
| offset | Bionic execução TLV | ns | 5592750.00 / 9214959.00 | 5158125.00 / 9874250.00 |
| offset | Bionic RSS TLV | bytes | 13492224.00 / 13598720.00 | 13549568.00 / 14123008.00 |

Os seis pares alternados por controle conservaram o retorno do bootstrap e as identidades de código. [Amostras nativas](../../tasks/evidencias/114-nativo-pareado.tsv) · [Amostras ART com a origem](../../tasks/evidencias/114-ART-origem-pareado.tsv)

A AET-103 comparou 14477 amostras com identidade e checksum coincidentes. Na liberação em lote de 16 KiB, os valores p50 / p95 foram 4458 / 7833 ns na origem e 4042 / 6458 ns na revisão final. As séries integrais foram coletadas em momentos diferentes. [Registros das séries](../../tasks/evidencias/114-validacoes.tsv)

O ensaio ART inclui p50, p95, extremos, CPU, RSS e GC dos drivers pareados. Os ambientes, permissões, alimentação e temperatura constam dos registros da coleta. Os comparativos observacionais preservam as ocorrências históricas de munmap, MAP_JIT, p95 de liberação e dispersão de ART. [Medições consolidadas](../../tasks/evidencias/114-desempenho.tsv) · [Ocorrências da AET-106](../../tasks/106-contratos-supervisao-diagnostico.md) · [AET-117](../../tasks/117-diagnostico-teste-map-jit.md)

## Diferenças da árvore aprovada

- O layout C do frame Linux tem arquivo próprio. A fachada mantém a entrega e a restauração, junto das operações de máscara. [AET-111](../../tasks/111-contexto-sinais-vm.md)
- O catálogo é da integração ARM64/Linux. A seleção e a publicação em Rust permanecem agrupadas, enquanto as pontes Assembly Linux têm fonte própria. [AET-112](../../tasks/112-integracao-estatica-arm64.md)
- O reuso da célula x18 permanece hipótese para a trilha existente. Reutilização do worker e mudanças de política da publicação continuam condicionais. [AET-091](../../tasks/091-x18-e-shadow-call-stack.md) · [AET-115](../../tasks/115-publicacao-recuperavel.md) · [AET-116](../../tasks/116-coordenacao-otimizacoes.md)

## Árvore de fontes

```text
src/
├── core/
│   ├── app/
│   │   ├── doctor.rs
│   │   ├── mod.rs
│   │   ├── probe.rs
│   │   ├── supervisor.rs
│   │   └── worker.rs
│   ├── constants/
│   │   ├── mod.rs
│   │   └── units.rs
│   ├── contracts/
│   │   ├── mod.rs
│   │   └── supervision.rs
│   ├── domain/
│   │   ├── diagnosis.rs
│   │   └── mod.rs
│   ├── foundation/
│   │   ├── failure.rs
│   │   └── mod.rs
│   └── mod.rs
├── interfaces/
│   ├── cli/
│   │   ├── args.rs
│   │   ├── call.rs
│   │   ├── doctor.rs
│   │   ├── exit.rs
│   │   ├── inspect.rs
│   │   └── mod.rs
│   └── mod.rs
├── lib.rs
├── main.rs
├── platforms/
│   ├── macos/
│   │   ├── memory/
│   │   │   ├── anonymous.rs
│   │   │   ├── copy.rs
│   │   │   ├── file.rs
│   │   │   ├── jit.rs
│   │   │   ├── mod.rs
│   │   │   ├── protection.rs
│   │   │   ├── publication_benchmark.rs
│   │   │   ├── regions.rs
│   │   │   ├── reservation.rs
│   │   │   └── residency.rs
│   │   ├── mod.rs
│   │   ├── process.rs
│   │   ├── signals/
│   │   │   ├── context.rs
│   │   │   └── mod.rs
│   │   └── thread_pointer/
│   │       ├── adaptation.rs
│   │       ├── bridge_frame.S
│   │       ├── cell.S
│   │       ├── check.S
│   │       ├── encoding.rs
│   │       ├── library.rs
│   │       ├── mod.rs
│   │       ├── probe.S
│   │       ├── slot.S
│   │       ├── strategy.rs
│   │       ├── tests.rs
│   │       ├── variants.S
│   │       ├── variants.rs
│   │       ├── window.rs
│   │       └── x18.rs
│   └── mod.rs
├── shared/
│   ├── algorithms/
│   │   ├── checksum.rs
│   │   ├── digest.rs
│   │   └── mod.rs
│   ├── codecs/
│   │   ├── binary/
│   │   │   ├── little_endian.rs
│   │   │   └── mod.rs
│   │   ├── mod.rs
│   │   └── zip/
│   │       ├── directory.rs
│   │       ├── extraction.rs
│   │       └── mod.rs
│   ├── mod.rs
│   └── testing.rs
└── subsystems/
    ├── android/
    │   ├── mod.rs
    │   └── package/
    │       ├── axml.rs
    │       ├── dex.rs
    │       ├── inspection.rs
    │       ├── inventory.rs
    │       ├── manifest.rs
    │       └── mod.rs
    ├── execution/
    │   ├── abi.rs
    │   ├── abi_mixed.S
    │   ├── elf/
    │   │   ├── dynamic.rs
    │   │   ├── error.rs
    │   │   ├── headers.rs
    │   │   ├── mod.rs
    │   │   ├── relocations.rs
    │   │   └── symbols.rs
    │   ├── loader/
    │   │   ├── binding.rs
    │   │   ├── mod.rs
    │   │   └── segments.rs
    │   ├── mod.rs
    │   ├── process/
    │   │   ├── entry.rs
    │   │   ├── initial_stack.rs
    │   │   └── mod.rs
    │   ├── runner/
    │   │   ├── input.rs
    │   │   ├── mod.rs
    │   │   └── report.rs
    │   └── tls.rs
    ├── linux/
    │   ├── arch/
    │   │   ├── aarch64_darwin/
    │   │   │   ├── art-images.tsv
    │   │   │   ├── linux_entry.S
    │   │   │   └── mod.rs
    │   │   └── mod.rs
    │   ├── clock.rs
    │   ├── descriptors/
    │   │   ├── exports.rs
    │   │   └── mod.rs
    │   ├── dispatch.rs
    │   ├── errno.rs
    │   ├── file_syscalls.rs
    │   ├── memory/
    │   │   ├── image.rs
    │   │   ├── mapping.rs
    │   │   ├── mod.rs
    │   │   ├── observation.rs
    │   │   ├── pins.rs
    │   │   └── syscalls.rs
    │   ├── mod.rs
    │   ├── procfs.rs
    │   ├── runtime/
    │   │   ├── identity.rs
    │   │   └── mod.rs
    │   ├── signals/
    │   │   ├── actions.rs
    │   │   ├── alt_stack.rs
    │   │   ├── code_ranges.rs
    │   │   ├── frame.rs
    │   │   └── mod.rs
    │   ├── sockets.rs
    │   ├── streams.rs
    │   └── threads/
    │       ├── clone.rs
    │       ├── futex.rs
    │       └── mod.rs
    └── mod.rs
```

## Commits de implementação

```text
f04daea test: fixa os quadros e chamadas diretas da ABI do worker ARM64
9e73d1b refactor: move a CLI para interfaces preservando a entrada do binário
c1ff444 refactor: move o backend para platforms e verifica os consumidores físicos
17e1497 refactor: move o resultado da supervisão para core/contracts
ba495ab refactor: encapsula o resultado do diagnóstico em core/domain
fc28493 refactor: isola o mapeamento de segmentos no loader
e366f41 refactor: reúne binding, relocações e RELRO no loader
1578666 refactor: isola a leitura limitada de imagens e provedores
2cdef7d refactor: separa a apresentação incremental do runner
fe2796c refactor: isola a construção da pilha inicial do convidado
806bd8e refactor: isola as entradas cooperativa e Bionic em ARM64
de3b2a4 refactor: tipa o offset de símbolo e verifica a entrada ARM64
22c1012 refactor: isola o backing e a divisão dos mapeamentos Linux
55f4883 refactor: agrupa a autorização e o selamento de imagens Linux
d128d67 refactor: isola a pinagem de pilhas e reservas de threads
7f0a375 refactor: separa as operações de memória da ABI Linux
9aad9cc refactor: atribui a descrição das faixas à memória convidada
39e42bd refactor: separa despacho estático, relógios e syscalls de arquivo
c22503f refactor: separa a publicação de recursos da tabela de descritores
93cc515 refactor: agrupa a identidade Linux do processo e da thread
9785e4a refactor: isola as filas e operações de futex
9f5859f refactor: reúne clone e frames de saída das threads Bionic
c91f24e refactor: nomeia erros compartilhados na fronteira da ABI Linux
94611ff test: delimita os quadros ARM64 pelo objeto anterior ao link
b4179c9 refactor: reúne a reserva Darwin, a liberação e o Drop
90b868d refactor: agrupa as proteções solicitadas e observadas no Darwin
7c0e589 refactor: isola a posse da pilha de sinais e sua pinagem
34b7869 refactor: separa ações Linux preservando a restauração direta de x18
a9fb491 refactor: isola a inscrição e consulta de faixas de código
317f3db refactor: isola a construção e retomada do frame Linux
0c9ec9d refactor: atribui ao Darwin a projeção do contexto nativo
6a08a19 refactor: separa a reserva e a vida da janela de medição TLV
27cc310 refactor: isola a emissão concreta dos sítios TLS
69b9f43 refactor: move o catálogo ART e preserva a composição da admissão
b93de61 refactor: separa as pontes ARM64 com definição única do quadro
294cf53 refactor: transfere as três reservas ao processo preparado
53e899c refactor: compõe o ciclo do worker descartável no QuickCore
e94e17d refactor: agrupa a leitura e a validação do diretório ZIP
fa4ea72 refactor: isola extração Stored e Deflate e conferência do CRC
781705b refactor: agrupa tipos e classificação do inventário APK
f5d4a0d refactor: isola a inspeção do pacote e o orçamento de extração
```
