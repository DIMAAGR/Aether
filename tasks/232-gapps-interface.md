# AET-232 — GApps na CLI e no Aether Settings

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-182, AET-227, AET-229

**Objetivo.** Configurar todo o ecossistema Google pelo Settings, sem terminal, ADB ou celular.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** O Settings mostra a opção do microG. Não há importação.

## Onde fica cada parte

Sem aplicativo novo. Um app à parte seria mais um item para instalar, assinar e atualizar, para uma tarefa feita poucas vezes, e repetiria funções que já têm dono.

| Interface | Papel |
| --- | --- |
| Aether Install | Receber o ZIP por seleção ou arrastando, mostrar o inventário, escolher e instalar |
| Aether Settings | Atualizar, remover, reverter, diagnosticar, escolher o provedor e cuidar das contas |
| CLI | As mesmas operações, com texto e JSON |

As três chamam o mesmo Core. Rever a decisão se a gestão deixar de caber no Settings.

## Trabalho

- O Install reconhece um ZIP de distribuição pelo conteúdo e não o confunde com um APK, que também é um ZIP.

- Comandos `inspect`, `plan`, `import`, `list`, `rollback` e `remove`, com JSON.
- Tela no Settings: arquivo, inventário, plano, progresso e resultado.
- Escolha dos componentes, com as dependências visíveis.
- Provedor: instalar, trocar, atualizar, remover e diagnosticar.
- Contas: adicionar, ver quais apps a usam e remover.
- Verificação automática que reprova DMG, commit ou release com componente proprietário.
- Aviso de privacidade, licença e provedor antes de confirmar.
- Natural CLI conforme o ADR 112.

## Critérios

- [ ] Arrastar e selecionar o ZIP no Install dão o mesmo inventário da CLI.
- [ ] Um ZIP que não é uma distribuição conhecida é recusado com o motivo, sem alterar nada.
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
