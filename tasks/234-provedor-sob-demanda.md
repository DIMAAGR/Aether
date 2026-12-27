# AET-234 — Provedor sob demanda: o processo certo, uma verificação

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-200, AET-201

**Objetivo.** Um app que chama outro inicia só o processo do componente pedido e espera o mínimo.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md#11-o-que-nos-trava-hoje). [Evidências](evidencias/231/README.md).

**Hoje.** A sessão de fundo inicia o processo da tela inicial, mesmo sem tela. Provedor de conteúdo em outro processo não é encontrado, o que para a Play Store original. O pedido de token leva 10,91 s com o microG fechado. O APK é inspecionado de novo no `installd` e em cada processo.

## Trabalho

- Em `neighbors/providers.rs`, achar o processo que declara o provedor, iniciá-lo e responder quando ele publicar, como `sibling_provider` já faz dentro do app.
- Na sessão de fundo, iniciar o processo do componente pedido, não o da tela inicial.
- Instrumentar a criação da sessão, o `installd` e o início de cada processo até o ART.
- Propor como verificar o APK uma vez por sessão, sobre o mesmo descritor, mantendo a garantia do [ADR 094](../docs/decisions/decisoes.md#adr-094--tentativa-de-abertura-por-identidade-da-sessão). Mudar essa fronteira exige decisão própria.
- Uma falha repetida do provedor não reabre a sessão a cada tentativa.

## Critérios

- [ ] Dois apps próprios: provedor em processo secundário, no principal e em ambos, comparados com o Android de referência.
- [ ] Negativos: provedor não exportado, permissão ausente, processo que morre antes de publicar e APK trocado entre processos.
- [ ] A Play Store original recebe `gservices` do microG.
- [ ] Tempo por etapa antes e depois, mesma build, ao menos 5 pares ABBA.
- [ ] App sem Google sem piora mensurável.
- [ ] Exposição no Aether Settings avaliada. Não há opção prevista: é correção de contrato.

## Risco e reversão

A sessão de fundo passa a ter processo principal sem tela. Abrir a janela depois precisa continuar funcionando. Reversão: voltar à escolha pela tela inicial.
