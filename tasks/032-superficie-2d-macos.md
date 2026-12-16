# AET-032 — Apresentar uma superfície 2D em janela no Mac

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Iniciar pelo Hello com WMS upstream e cena Rust. Vincular superfície e apresentação à concessão verificada.

**Estado** — Em andamento.
**Dependências** — [AET-031](031-activity-headless.md), [preparação da AET-069](069-fixture-visual-probe.md#preparação), [AET-036](036-buffers-compartilhados.md) quando buffers atravessarem processos.

## Controle do host em 15 dez. 2026

Executar `target/release/aether test graphics` no laboratório com sessão gráfica. O [controle do Hello](../tests/differential/hello-surface.py) verifica a assinatura, o conteúdo do APK e o digest da [captura do Android](evidencias/069-referencia.tsv). O [adaptador AppKit](../src/platforms/macos/surface.swift) recebe uma cópia RGBA imutável, com linha de 1084 pixels para 1080 úteis. A [prova Swift](../tests/fixtures/graphics-buffer/hello.swift) verifica as dimensões, os bytes entregues à camada, uma única janela visível para duas submissões, recusa de stride inválido, remoção da camada e recusa após revogação. Mac M3, macOS 27.0, swiftc do Xcode local. Lote 65b8e3f03d. O teste separado da AET-036 cobre IOSurface, Metal e memória compartilhada do host.

**Limite da evidência.** A janela mostra a referência gravada. O adaptador ainda está isolado do compositor hospedado. Visibilidade e conteúdo da camada não demonstram apresentação do frame ao monitor. Não enviar confirmação de desenho ou liberar o buffer Android por esse sinal.

**Integração pendente.** O [Core](../src/core/app/activity.rs) fixa o APK headless. A admissão do Hello precisa associar seu hash, assinatura, pacote e componente ao resultado do PackageManager, preservar armazenamento privado e transportar a identidade verificada até o Zygote e Binder. O [alocador](../src/subsystems/android/graphics_allocator.rs) só aceita produtores específicos. Evitar adicionar um UID genérico permitido. No [compositor](../src/subsystems/android/display/surface_flinger.rs), a cena de WindowAuthority confere o produtor e guarda o primeiro buffer em pending. Acoplar a saída por geração, aguardar sincronização, conferir recorte, formato e espaço de cor, entregar ao thread principal e correlacionar apresentação e retirada sem reutilizar a captura do teste.

## Entrega

Exibir conteúdo próprio da Activity em uma janela macOS iniciada pela CLI.

## Critérios de conclusão

- [ ] Correlacionar ID do frame, transação aceita, fence concluída e apresentação real pela janela da CLI. Rejeitar quadro sem origem no produtor Android. A confirmação de transação sozinha é insuficiente.
- [ ] Adquirir a superfície sob demanda por geração e consumidor. AppKit apresenta e entrega eventos. A autoridade de configuração, composição e foco continua no Rust.

- [ ] Apresentar somente a superfície autorizada da geração ativa, rejeitar produtor ou token alheio e revogar antes de liberar. AppKit não decide política. A prova adicional sem decisão do WMS permanece na AET-119.
- [ ] Conferir o conteúdo exibido com a referência e registrar a configuração de superfície e escala.
- [ ] Confirmar propriedade e limpeza de recursos ao fechar a janela.
- [ ] Avaliar apresentação nativa por AppKit e Core Animation, adicionando IOSurface ou Metal quando o contrato de formato, vida útil e sincronização exigir. Comparar os pixels produzidos pelo app, fronteira de buffers, escala e resize. Validar autorização, isolamento e liberação do último frame. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
