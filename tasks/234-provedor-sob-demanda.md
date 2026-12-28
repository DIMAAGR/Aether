# AET-234 — Provedor sob demanda: o processo certo, uma verificação

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-200, AET-201

**Objetivo.** Um app que chama outro inicia só o processo do componente pedido e espera o mínimo.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md#11-o-que-nos-trava-hoje). [Evidências](evidencias/231/README.md).

**Hoje.** A sessão de fundo inicia o processo da tela inicial, mesmo sem tela. Provedor de conteúdo em outro processo não é encontrado, o que para a Play Store original. O pedido de token leva 10,91 s com o microG fechado. O APK é inspecionado de novo no `installd` e em cada processo.

## Trabalho

- Em `neighbors/providers.rs`, achar o processo que declara o provedor, iniciá-lo e responder quando ele publicar, como `sibling_provider` já faz dentro do app.
- Na sessão de fundo, iniciar o processo do componente pedido, não o da tela inicial.
- Instrumentar a criação da sessão, o `installd` e o início de cada processo até o ART.
- Propor como verificar o APK uma vez por sessão, sobre o mesmo descritor, mantendo a garantia do [ADR 094](../docs/decisions/decisoes.md#adr-094--tentativa-de-abertura-por-identidade-da-sessão). Mudar essa fronteira exige decisão própria.
- Uma falha repetida do provedor não reabre a sessão a cada tentativa.

## Decomposição antes da mudança

Uma sessão do microG, 11,41 s do pedido de token até a resposta. O exame completo do APK rodava quatro vezes: núcleo 1341 ms, `installd` 1364, processo `:ui` 1375 e processo principal 1362. Eram 5,44 s, 48% do total. Os 2,04 s iniciais são sobretudo esse exame e a leitura do APK.

## Desenho

1. **Exame uma vez.** Quem precisa só da identidade lê manifesto e índice. O exame completo guarda um veredito ([ADR 116](../docs/decisions/decisoes.md#adr-116--exame-do-conteúdo-do-apk-uma-vez-por-arquivo-e-por-regra)).
2. **Uma leitura por processo.** O arquivo já conferido não é relido para conferir de novo.
3. **Provedor em qualquer processo do app.** O manifesto decide quem o declara e se quem pediu pode usar, antes de iniciar algo. O processo inicia uma vez e quem espera recebe a resposta quando ele publica, ou uma recusa se ele morrer antes.
4. **Processo da tela só quando há tela.** Na sessão de fundo ele nasce parado e só segue quando uma tela ou um componente dele for pedido. Assim a sessão não muda de processo principal e o login em `:ui` continua funcionando. Trocar o processo principal foi descartado porque `direct_activity` recusaria as telas `:ui`.

Os quatro estão implementados. No 4, o processo da tela já existe e espera: continua parado até uma tela, um componente dele ou uma mensagem que o prenda.

## Critérios

- [ ] Dois apps próprios: provedor em processo secundário, no principal e em ambos, comparados com o Android de referência.
- [ ] Negativos: provedor não exportado, permissão ausente, processo que morre antes de publicar e APK trocado entre processos.
- [x] A Play Store original recebe `gservices` do microG. Abre até a tela de entrada. [Evidência](evidencias/234/README.md)
- [x] Tempo por etapa antes e depois, ao menos 5 pares ABBA: 10,83 s para 3,53 s. [Evidência](evidencias/234/README.md)
- [x] App sem Google sem piora mensurável: cinco apps do M07, seis aberturas por célula.
- [ ] Janela aberta depois da sessão de fundo, com o processo da tela parado, em execução real. Hoje só testes de unidade.
- [x] Exposição no Aether Settings avaliada. Não há opção prevista: é correção de contrato.

## Risco e reversão

A sessão de fundo passa a ter processo principal sem tela. Abrir a janela depois precisa continuar funcionando. Reversão: voltar à escolha pela tela inicial.

## Leituras repetidas de `resources.arsc` · 28/12/2026

A [tela translúcida](199-menu-em-tela-cheia.md#tela-translúcida-mostra-a-de-baixo-02367225) precisa dos temas do APK. Medição com relógio temporário na build de auditoria, uma abertura de cada app:

| App | Leituras | Cada uma |
| --- | --- | --- |
| AntennaPod | 5 | 7,9 a 9,8 ms |
| VLC | 4 | 13,9 a 14,4 ms |
| Fossify Math | 1 | 8,2 ms |

Quase tudo é a leitura do arquivo. Interpretar os temas custou de 0,03 a 0,9 ms. AntennaPod e VLC já liam a tabela por terem referências nos componentes. No Fossify Math a leitura é nova. Guardar o manifesto resolvido junto do APK verificado evitaria as repetições, de 32 a 42 ms nesses dois apps. É o mesmo critério das reinspeções redundantes desta tarefa.
