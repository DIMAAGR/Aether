# AET-201 — Contas do Android com autenticador instalado

**Marco:** M07.5 · **Estado:** Em andamento · **Versão:** 0.22.1+140 · **Depende de:** AET-200, AET-182

**Origem.** [Levantamento do ecossistema Google](../docs/research/ecossistema-google.md).

## Problema

O `AccountManager` responde sempre que não há contas nem autenticadores. Um app que registra o próprio tipo de conta não consegue criá-la.

## Critérios de aceite

Com autenticador próprio de teste e dados sintéticos, sem conta pessoal:

- [x] Criar, listar, atualizar e remover uma conta, com os dados preservados ao reabrir (`facades/accounts.rs`, `0.22.0+139`).
- [x] Outro app só vê a conta conforme a visibilidade (`VISIBILITY_VISIBLE` / `VISIBILITY_NOT_VISIBLE`) e nunca lê senha/token de outro dono (`EX_SECURITY`).
- [x] Senha e token ficam cifrados em repouso (CryptoKit AES-GCM-256 via `key_wrapping::seal_message` / Secure Enclave P-256 HPKE) e não aparecem em texto puro no disco, log, evidência nem saída da CLI.
- [x] Remover o autenticador remove as contas dele (`container::uninstall` → `accounts::remove_by_owner`).
- [x] Settings e CLI listam e removem contas pelo mesmo Core (`aether accounts list [--json] | remove <tipo> <nome>` na `0.22.0+139`; aba `Accounts` do `Aether Settings` com folha de confirmação destrutiva na `0.22.1+140`).
- [x] Sem autenticador instalado, a resposta e o custo atuais não mudam (verificado em teste unitário: zero escrita/criptografia quando vazio).
- [ ] Casos na suíte diferencial e M00 no encerramento do lote.
