# AET-181 — Integração web e validação entre regimes

**Estado** · Planejada para M16. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G2, G10.2–3, G11, G12 e D–G. Consultar [evidências de partida](evidencias/169/matriz-validacao-d.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (L1 e K1–10) e [coorte M16](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-070](070-compatibilidade-apps-reais.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-130](130-consolidacao-qgk.md), [AET-144](144-compartilhamento.md), [AET-146](146-escala.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-157](157-qualidade-arquitetural.md), [AET-168](168-auditoria-servicos-system-server.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Classificar os pedidos reais em VIEW, Custom Tabs e WebView incorporada. Inventariar navegação, callbacks, dados por origem e provedores exigidos. Não inferir suporte a um contrato pelo sucesso de outro.
- [ ] Integrar apenas os contratos demonstrados ao proprietário pertinente. Para conteúdo incorporado avaliar WebKit nativo sob demanda com dados separados por aplicativo. Registrar incompatibilidades em aberto.
- [ ] Usar conteúdo local controlado para confirmar navegação, volta, histórico, isolamento entre apps e revogação. Separar resolução de navegador, entrega externa real e composição dentro do aplicativo.
- [ ] Recusar esquema indevido, gesto consumido e acesso cruzado a dados. Auditar a matriz de responsabilidades dos três regimes, incluindo os itens que ficaram bloqueados nas coortes anteriores.
- [ ] Comparar inicialização, interação, memória e encerramento dos três regimes em ordem intercalada. Encaminhar resultados e pendências D–G à AET-169, que mantém o aceite global.

## Primeiro pedido real (27/12/2026)

O login do Google no microG `0.3.19.252432` cria uma `WebView` e fecha o app, porque a sessão não tem provedor. [Evidência](evidencias/201/microg-login-sem-webview.txt). Ele bloqueia a [AET-201](201-contas-locais.md).

A `WebView` incorporada passou para a [AET-226](226-webview-nativa.md), no M07.5, que tem o resultado da comparação. Hipóteses de partida:

1. **WebView do Android.** A imagem `android-35/google_apis_ps16k` do SDK local contém `WebViewGoogle.apk.gz` e `TrichromeLibrary.apk.gz`, observados por busca de nomes na `system.img`. Não foram extraídos nem abertos. Pontos a provar: processo isolado do renderizador, JIT sob W^X, desenho pelo functor do HWUI, memória e licença. Por ser do Google, não pode ser redistribuída sem avaliação.
2. **Provedor próprio sobre o WebKit do macOS.** Processo e memória do sistema, mas exige implementar as classes do provedor, e a página de login do Google pode recusar o navegador.

## Links no navegador padrão

Ideia do mantenedor em 27/12/2026: abrir o site no navegador padrão do Mac. É o caminho recomendado para `VIEW` de `http` e `https`, em que o app só quer mostrar a página. Não serve para o login do microG, que precisa do cookie e do objeto `mm` dentro do app. Custom Tabs que esperam retorno precisam de prova própria.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M16. A prova desta tarefa cobre somente seus contratos.
