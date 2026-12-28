# AET-240 · Leitor que não acorda com `shutdown`

**Marco:** M07.5 · **Origem:** um teste do zygote que ficou parado em 28/12/2026

## Problema

No macOS 27.0 (26A428), uma thread parada em `recv` num par de soquetes Unix pode não acordar quando o soquete é encerrado por `shutdown`. `poll` já diz que há o que ler, e a thread continua dormindo. Quem espera essa thread fica parado também.

[Programa que reproduz](evidencias/240/shutdown_wake.c), fora do Aether, duas execuções de até 15 mil voltas por modo:

| O que acorda o leitor | Resultado |
| --- | --- |
| `shutdown` da própria ponta | Parou nas voltas 2414 e 5003 |
| `shutdown` de escrita da outra ponta | Parou nas voltas 1694 e 6003 |
| `shutdown`, com `poll` antes de `recv` | Nenhuma parada |
| `close` da outra ponta | Nenhuma parada |
| Chegada de dados | Nenhuma parada |

A causa dentro do kernel não foi investigada. Outras versões do macOS não foram testadas.

## Critérios

- [x] O leitor do zygote espera em `poll` (`Interruptible`).
- [ ] Revisar os outros canais em que uma thread lê e outra encerra por `shutdown`: `binder/context_transport`, `binder/bridge`, `binder/policy`, `properties/service`, `authority/file_bridge`, `vold`, `visual/neighbors`, `visual_request` e `direct_domain`. Trocar só onde a leitura bloqueia sem prazo.
- [ ] Conferir se explica fechamentos lentos já vistos. Hoje é só hipótese.
- [ ] Repetir o programa em outra versão do macOS.

Nada a expor no Aether Settings.
