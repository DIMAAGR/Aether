# Trace, escopo e duração mínima da abertura

[AET-244](../../../tasks/244-perfil-hierarquico.md) · [AET-245](../../../tasks/245-perfil-controles.md) · 29/12/2026 · sobre `be2f97b1` e a [árvore do perfil](tdd_profile_tree.md).

## Contrato

- **Trace** é o fluxo de eventos com rótulo `Trace` e o campo `limits` (fila, eventos, bytes e duração). Retém até 2 MiB de `Event`, com fila de 4096, relatório de até 20 MiB e 600 s. Mesmo cheio e com os nomes mais longos aceitos, o relatório cabe, então não é recusado depois da abertura. O excedente entra em `loss` e `discarded`, e o modo não muda. O detalhado mantém os limites anteriores.
- **`--profile-scope package`** é o alcance que toda captura já tem. O parser recusa outro valor, e um escopo novo não compila sem tratamento explícito.
- **`--profile-min-duration`** corta a lista na escrita, na thread consumidora. O produtor envia os mesmos eventos e faz as mesmas leituras de relógio. Ficam os eventos com a duração pedida e todos os ancestrais presentes no lote. No agregado ficam os métodos com ao menos uma chamada desse tamanho, com os totais de todas as chamadas.
- Perda, tempo próprio e caminho crítico vêm do lote inteiro. `selection` informa mínimo, unidade, total e listados, e só aparece quando a opção foi pedida.
- **Próxima abertura.** `profile-next arm` recusa as três opções com saída 2 e motivo próprio, sem chamar o Core nem repetir valores. O registro v2 tem 90 bytes e só guarda o modo. R245-NEXT8 e a gramática da CLI, fora da autorização, exigem a recusa de Trace nesse caminho.

`metrics`, `focus`, `html` e `out` seguem recusados antes de resolver o alvo.

## Expectativas revistas

`inventory.py check tools/architecture/legacy.json` terminou com 0, e nenhum dos três casos está no manifesto congelado. A recusa antiga descrevia um estado inacabado desta campanha, por decisão do coordenador.

| Caso | Antes | Depois |
|---|---|---|
| P245-01F | as três opções sozinhas dão USAGE | combinadas com uma opção ainda sem suporte dão USAGE. As recusas de `focus`, `metrics`, `html` e `out` continuam |
| R244-GATE1 | `launch_profiled(Trace)` falha | Trace abre uma vez, com as mesmas quatro leituras de relógio, sem concessões e sem dados privados |
| R245-NEXT2 | `Arm(Trace)` falha | sem mudança, porque a reserva continua recusando |

R245-RFSL1, caso novo da frente anterior desta mesma onda, exigia as três recusas e falhou (150911.9GYtT2S4). A coordenação retirou essas três linhas, porque o contrato da campanha pede as opções, e manteve as demais recusas (151117.JzhU2fML). `SEL6` cobre o contrato novo.

## Alternativas rejeitadas

- Filtrar no produtor mudaria o tempo próprio e esconderia perda.
- Uma função pública nova exigiria exportação em `activity/mod.rs`, de outra frente. `launch_profiled` aceita o modo, como antes, ou o par modo e mínimo.
- Reservar Trace exigiria um registro v3 e rever NEXT8, o tamanho fixo do registro e a gramática.

## `timed_result` no catálogo de pontos

`sites.rs` tinha a lista de entradas repetida em três lugares. Agora há uma constante, com `timed_result`. `site_catalog.py` aceita o mesmo nome como intervalo. O controle Rust `sites::tests::verdict_entry` passou na consolidação (151947.wIxmn95j).

## Leitor

`openings.py` aceita `Trace`, `limits` e `selection`. Uma lista de eventos cortada não sustenta comparação, porque suas somas omitem chamadas curtas. Uma lista de métodos cortada sustenta, mas a ausência de um método não prova nada. Relatórios v2 anteriores continuam aceitos.

## Provas

| Caso | Red | Green | Após refatoração |
|---|---|---|---|
| SEL1 eventos e ancestrais | EB6FyYsp | jBBx7rec | 2QEQz5wK |
| SEL2 perda | LXl4wFEZ | 3EJCCTK3 | nVD1qoUh |
| SEL3 agregado | 0ttCqZCg | XoQTRyCF | V94pMI0U |
| SEL4 trace | v4cHnmer | 7cpaGjrP | 3MzH6hng |
| SEL5 trace cheio cabe | WfSXWeJ4 | Ib6VRbMc | DoT19OtU |
| SEL6 comando | cQ1D3LUL | YRdBeulT | TEqB3Fgt |
| SEL7 reserva | ATrHthoF | JhlmAlNV | ys6PTDR0 |
| SEL8 lista de eventos cortada | LAkms8l4 | xt5PJjdq | – |
| SEL9 lista de métodos cortada | HC7gkn5J | s43byilm | – |
| SEL10 leitor de trace | mBWBchyb | 0vvAQzTM | – |
| SEL11 exportador real | 1J8U4LlL | ExBmww3c | – |
| SEL12 catálogo Python | MKgTsxb3 | o0Gon8R1 | KFXDbcBD |

SEL1, 3 e 4 falharam uma vez entre Red e Green (VglFfAU8, 5qRM9AAw, q1IZzaTW) porque o caso novo recuava o relógio depois do início da captura. Corrigido no caso. GATE1 revisto passou em yXiPrE5O, sem Red próprio. 41 de 42 casos dependentes passaram, com RFSL1 como única falha, depois revisto como descrito acima. SEL13 passou no binário real (151924.4scO2ryI).

A montagem de `open_reservation.py` e o literal `Ticket` do teste interno P245-DIRECT receberam o mínimo ausente, sem mudar expectativas.

Limites: uma captura cobre só as etapas do Core no próprio processo. A compilação do projeto e os testes Rust internos não foram executados aqui. Reversão: retirar `Selection`, `Statement`, `Limits::of` e as chaves `limits` e `selection`.
