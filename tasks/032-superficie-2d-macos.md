# AET-032 — Apresentar uma superfície 2D em janela no Mac

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md).

[Counter instalado](evidencias/033-counter-host.md) · A janela interativa lê a memória compartilhada via Metal. Cliques e quadros sucessivos observados no APK. O fechamento e a validação entre consumidores têm critérios próprios.

[Prévia do Hello instalado](evidencias/069-hello-host.md) · O primeiro buffer chegou ao AppKit.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Iniciar pelo Hello com WMS upstream e cena Rust. Vincular superfície e apresentação à concessão verificada.

**Estado** — Concluída · 6/6 critérios. Abertura pública, apresentação Metal, geração, escala e liberação. [Evidências e regressão](evidencias/118/lote-m06.md) · Aprovada.
**Dependências** — [AET-031](031-activity-headless.md), [preparação da AET-069](069-fixture-visual-probe.md#preparação), [AET-036](036-buffers-compartilhados.md) quando buffers atravessarem processos.

[Fechamento e redimensionamento antes do primeiro quadro](evidencias/118/primeiro-quadro.md) · AET-032, AET-033 e AET-132.

## Controle do host em 15 dez. 2026

Executar `target/release/aether test graphics` no laboratório com sessão gráfica. No terminal interativo, o grupo graphics sozinho permanece aberto por 15 s. Em lote, watch ou saída redirecionada não há espera implícita. Para inspeção manual, usar `./target/release/aether test graphics --hold 10`. A espera opcional de 1 a 300 segundos começa após verificar a camada e entra na duração do teste. Excluir essas rodadas de medições. O [controle do Hello](../tests/differential/hello-surface.py) verifica a assinatura, o conteúdo do APK e o digest da [captura do Android](evidencias/069-referencia.tsv). O [adaptador AppKit](../src/platforms/macos/surface.swift) recebe uma cópia RGBA imutável, com linha de 1084 pixels para 1080 úteis. A [prova Swift](../tests/fixtures/graphics-buffer/hello.swift) verifica as dimensões, os bytes entregues à camada, uma única janela visível para duas submissões, recusa de stride inválido, remoção da camada e recusa após revogação. Mac M3, macOS 27.0, swiftc do Xcode local. Lote 65b8e3f03d. O teste separado da AET-036 cobre IOSurface, Metal e memória compartilhada do host.

**Limite da evidência.** A janela mostra a referência gravada. O adaptador ainda está isolado do compositor hospedado. Visibilidade e conteúdo da camada não demonstram apresentação do frame ao monitor. Não enviar confirmação de desenho ou liberar o buffer Android por esse sinal.

**Ponto de partida da integração.** O [Core](../src/core/app/activity.rs) fixa o APK headless. A admissão do Hello precisa associar seu hash, assinatura, pacote e componente ao resultado do PackageManager, preservar armazenamento privado e transportar a identidade verificada até o Zygote e Binder. O [alocador](../src/subsystems/android/graphics_allocator.rs) só aceita produtores específicos. Evitar adicionar um UID genérico permitido. No [compositor](../src/subsystems/android/display/surface_flinger.rs), a cena de WindowAuthority confere o produtor e guarda o primeiro buffer em pending. Acoplar a saída por geração, aguardar sincronização, conferir recorte, formato e espaço de cor, entregar ao thread principal e correlacionar apresentação e retirada sem reutilizar a captura do teste.

## Entrega

Exibir conteúdo próprio da Activity em uma janela macOS iniciada pela CLI.

## Critérios de conclusão

- [x] Correlacionar ID do frame, transação aceita, fence concluída e apresentação real pela janela da CLI. Rejeitar quadro sem origem no produtor Android. A confirmação de transação sozinha é insuficiente.
- [x] Adquirir a superfície sob demanda por geração e consumidor. AppKit apresenta e entrega eventos. A autoridade de configuração, composição e foco continua no Rust.

- [x] Apresentar somente a superfície autorizada da geração ativa, rejeitar produtor ou token alheio e revogar antes de liberar. AppKit não decide política. A prova adicional sem decisão do WMS permanece na AET-119.
- [x] Conferir o conteúdo exibido com a referência e registrar a configuração de superfície e escala.
- [x] Confirmar propriedade e limpeza de recursos ao fechar a janela.
- [x] Avaliar apresentação nativa por AppKit e Core Animation, adicionando IOSurface ou Metal quando o contrato de formato, vida útil e sincronização exigir. Comparar os pixels produzidos pelo app, fronteira de buffers, escala e resize. Validar autorização, isolamento e liberação do último frame. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

### Inspeção interativa do Hello

Em 15 dez. 2026 no mesmo M3, o teste em terminal com `./target/release/aether test graphics` permaneceu 15,0002 s no laço de eventos após a validação do conteúdo (9c5e5e3459, 2/2). Uma captura da própria NSWindow pelo número publicado no stdout mostrou “Hello, Android!” ao centro. A janela foi recolhida. A opção explícita de 20 s registrou 20,0016 s em ebc07fbf84. A execução automática sem espera passou em 2827924682. O teste recusa duração negativa, acima de 300, não inteira e opção fora do grupo gráfico. A inspeção de janela continua separada da prova de origem Android ao vivo.

[Painel de seleção do Input](evidencias/118/painel.md) · Dois buffers RGBA apresentados sobre a superfície principal, com retirada, conferência de pixels e foco preservado no campo Android.

[Redimensionamento contínuo](evidencias/118/resize.md) · O Layout recalculou o conteúdo no quadrado, na paisagem e no retorno ao retrato. A densidade do display permaneceu fixa.
