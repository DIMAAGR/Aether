# AET-201 — Contas do Android com autenticador instalado

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-200, AET-182

**Origem.** [Levantamento do ecossistema Google](../docs/research/ecossistema-google.md).

## Problema

O `AccountManager` responde sempre que não há contas nem autenticadores. Um app que registra o próprio tipo de conta não consegue criá-la.

## Critérios de aceite

Com autenticador próprio de teste e dados sintéticos, sem conta pessoal:

- [ ] Criar, listar, atualizar e remover uma conta, com os dados preservados ao reabrir.
- [ ] Outro app só vê a conta conforme a visibilidade e a assinatura, como no Android 15 de referência.
- [ ] Senha e token ficam cifrados em repouso e não aparecem em log, evidência nem saída da CLI.
- [ ] Remover o autenticador remove as contas dele.
- [ ] Settings e CLI listam e removem contas pelo mesmo Core.
- [ ] Sem autenticador instalado, a resposta e o custo atuais não mudam.
- [ ] Casos na suíte diferencial e M00 no encerramento do lote.
