# AET-237 — Tempos por etapa em todo o runtime

**Marco:** a definir com o mantenedor · **Estado:** Planejada · **Depende de:** AET-206, AET-234

**Objetivo.** Saber onde está o gargalo de qualquer operação do Aether sem instrumentar de novo a cada investigação.

**Origem.** Pedido do mantenedor em 27/12/2026, para depois da AET-234.

**Hoje.** O módulo `platforms/macos/stages.rs` cobre a abertura no QuickCore, o `installd` e o início dos processos do app. O formato e o comparador estão em [tools/profile](../tools/profile/README.md#tempos-por-etapa).

## Trabalho

- Cobrir janela, composição, Binder, serviços, instalação, atualização, contas e encerramento.
- Guardar execuções com rotação e limite de espaço, sem dados do usuário.
- Mostrar no Aether Studio o formato `aether-stages/1`.

## Critérios

- [ ] Desligado, sem custo mensurável. Ligado, custo por registro medido e publicado.
- [ ] Tempo exclusivo não conta duas vezes o que está aninhado.
- [ ] Nenhum nome de app, conta, caminho ou conteúdo no registro.
- [ ] Exposição no Aether Settings avaliada.
