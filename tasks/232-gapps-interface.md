# AET-232 — GApps na CLI e no Aether Settings

**Marco:** M07.5 · **Estado:** Planejada, aguarda o [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) · **Depende de:** AET-182, AET-227, AET-229

**Objetivo.** Configurar todo o ecossistema Google pelo Settings, sem terminal, ADB ou celular.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** O Settings mostra a opção do microG. Não há importação.

## Trabalho

- Comandos `inspect`, `plan`, `import`, `list`, `rollback` e `remove`, com JSON.
- Tela no Settings: arquivo, inventário, plano, progresso e resultado.
- Escolha dos componentes, com as dependências visíveis.
- Provedor: instalar, trocar, atualizar, remover e diagnosticar.
- Contas: adicionar, ver quais apps a usam e remover.
- Verificação automática que reprova DMG, commit ou release com componente proprietário.
- Aviso de privacidade, licença e provedor antes de confirmar.
- Natural CLI conforme o ADR 112.

## Critérios

- [ ] Mesmo plano e mesmo hash nas duas interfaces.
- [ ] O Settings não decide nada: só chama a CLI.
- [ ] O diagnóstico diz o que falta e como resolver, sem expor conta ou token.
- [ ] A verificação de publicação recusa um APK do Google plantado de propósito.
- [ ] Cancelar em qualquer ponto não deixa restos.
- [ ] Cada exclusão aparece em linguagem simples.
- [ ] Percurso completo por uma pessoa sem terminal, ADB nem extração.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Interface prometer mais do que funciona. Só publicar o que a AET-229 provar.
