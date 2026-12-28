# AET-225 — Zephyr 0.1: primeira versão usada junto com o M07.5

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** nada novo. Junta entregas já feitas na [AET-210](210-zephyr-qgk-ciclo-vida.md), [AET-212](212-zephyr-memoria-zero-copy.md), [AET-213](213-zephyr-compositor.md) e [AET-214](214-zephyr-frame-scheduler.md).
**Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental)

## Objetivo

O mantenedor decidiu em 26/12/2026 que o Zephyr e o M07.5 andam juntos. O Zephyr sai em versões pequenas (0.1, 0.2, 0.3), e o M07.5 não espera o motor completo.

## O que entra no 0.1

Só o que já está no código e funciona sem opção escondida:

- escolha entre Legacy e Zephyr na CLI e no Settings;
- imagem do app em `IOSurface`, sem cópia pela memória da CPU;
- quadros adiantados quando a tela está lenta;
- camada única do Flutter direto da GPU;
- buffers criados e soltos conforme o uso, pelo QGK.

Fica fora a mistura de camadas na GPU, que segue desligada por padrão. HWUI, Skia, ANGLE e a janela em Swift continuam no caminho.

## Critérios

Primeira passada em nove apps: seis abrem, trocam de tamanho e dão a mesma imagem nos dois motores. [Evidências](evidencias/225/README.md).

- [ ] Lista de apps do M07 e do M07.5, cada um aberto em Legacy e em Zephyr na mesma build, com ID da evidência.
- [ ] Em cada app: abrir, tocar, digitar quando houver campo, rolar, menu ou diálogo, tela cheia, fechar e abrir de novo.
- [ ] Nenhuma falha fatal nos logs, nenhuma tela preta e nenhum processo sobrando ([ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo)).
- [ ] Imagem igual à do Legacy nas telas paradas, ou diferença explicada.
- [ ] Memória, processador e toque sem piora em relação ao Legacy, em pares alternados.
- [ ] Voltar ao Legacy funciona em qualquer app, sem perder dados.
- [ ] Settings conferido com a escolha visível e a troca valendo na próxima abertura.
- [ ] Defeito achado aqui vira correção geral, nunca por nome de pacote.

## Depois

Tornar o Zephyr o padrão é uma decisão separada, do mantenedor, com esta matriz completa. O 0.2 recebe o que já tiver prova: mistura na janela ([AET-213](213-zephyr-compositor.md)) e ritmo dos quadros ([AET-214](214-zephyr-frame-scheduler.md)). As etapas seguintes continuam na ordem do ADR 113.

## Estado em 28/12/2026

[Segunda passada](evidencias/225/README.md#segunda-passada-em-28122026): 15 apps nos dois motores, imagem igual ou diferença explicada, nenhuma falha fatal. Memória: equivalente nos dois motores, [medida por processo](evidencias/225/README.md#memória-por-processo-em-28122026). Falta: atraso do toque, digitação, menus, tela cheia e os apps do M07 que não estão no laboratório.
