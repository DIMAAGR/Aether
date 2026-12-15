# AET-119 — Avaliar a substituição seletiva de componentes internos Android por implementações nativas do Aether

**Estado** — Investigação iniciada no M05. Consolidação durante M06. Substituições condicionais entre M06 e M07, salvo a exceção do ADR 028.

**Dependências das substituições** — M06 concluído, [AET-043](043-bench-sessao.md), [AET-125](125-qgk-servicos-sob-demanda.md) e cenários pertinentes da [AET-118](118-android-native-stabilization.md).

**Origem** — Pedido do mantenedor em 9 dez. 2026, durante a [auditoria de fechamento AOSP do M05 e do M06](../docs/research/fechamento-dependencias-m05-m06.md).

[Execuções](evidencias/119-home.tsv) · [AVD](evidencias/119-home-avd.log) · [macOS](evidencias/119-home-macos.log) · [ANR e attach](evidencias/119-62c870d0.log) · [Reprodução](../tests/differential/README.md#aet-119--home-transitória)

## Sequência de trabalho

Antes do M06, registrar candidatos e seus contratos na [investigação do M05](evidencias/030-qgk.md). Distinguir espera do framework, custo do componente e trabalho artificial da prova. Testar primeiro a remoção do acoplamento no supervisor. Após M06 e antes de M07, usar AET-043 e as fronteiras de posse da AET-125 para selecionar comparações com os cenários disponíveis da AET-118. Exigir matriz de ABI, permissões, falhas, dependências, licença e reversão por candidato. A conclusão da AET-118 não bloqueia a referência funcional.

## HOME e WindowManager

- [x] Mapear a [superfície Binder e os vínculos internos](../docs/research/home-window-manager.md) de AMS, ATMS, WMS, DMS, IMS e SurfaceFlinger. Comparar custos de integração e riscos das três alternativas.
- [x] Executar o [cliente NoDisplay de identidade própria](evidencias/119-home.md) no Android de referência e preservar os controles hospedados.
- [ ] Verificar em ambiente independente o pacote próprio antes do desbloqueio, seleção pelo sistema, ausência de processos permanentes, autorização e sete eventos. Não reutilizar UID ou concessão de android:ui.
- [ ] Na consolidação após M05, capturar Binder e chamadas locais por cenário do M06. Em AET-043, medir separadamente boot, idle, WMS, backend, primeiro frame e liberação por consumidor.
- [ ] Após M06, comparar controle Java com backend nativo, migração progressiva e viabilidade do recorte nativo completo em Rust. Registrar custo por fronteira, necessidade de adaptadores, reversão e decisão por capacidade conforme [ADR 066](../docs/decisions/decisoes.md#adr-066--home-e-autoridade-de-janelas).

## Pergunta

O APK do usuário continua original: DEX, recursos, bibliotecas nativas e assinatura. A infraestrutura que oferece os contratos de que ele depende não precisa rodar como código Android interpretado. Esta tarefa avalia quais componentes internos do sistema podem ser oferecidos por serviços e bibliotecas nativos do Aether com o mesmo contrato observável. Exemplos são serviços Java do SystemServer, daemons e bibliotecas de plataforma.

## Recorte

- O trabalho atual do M05 e do M06 roda as implementações upstream: SystemServer Google, módulos APEX r1 e bibliotecas da imagem. Ele estabelece a baseline funcional desta avaliação. Em geral, nenhuma tarefa anterior antecipa uma substituição. A exceção é um componente fortemente dependente do kernel Linux, nas condições do [ADR 028](../docs/decisions/decisoes.md#adr-028--lmkd-da-sessão-em-rust-e-serviços-ligados-ao-kernel-linux). Entre os precedentes estão o `installd`, pelo [ADR 027](../docs/decisions/decisoes.md#adr-027--installd-da-sessão-em-rust), o `lmkd` e o HAL de bateria, pelo [ADR 029](../docs/decisions/decisoes.md#adr-029--hal-de-bateria-da-sessão-em-rust).
- A implementação upstream continua como referência diferencial de cada componente avaliado. Uma substituição só é aceita com diferencial que mostre o mesmo comportamento observável pelo app, inclusive erros, permissões e casos negados.
- Cada candidato é escolhido por medição: custo de inicialização, memória, latência, superfície de manutenção ou ganho de integração com o host. Não basta ser componente AOSP nem ser de implementação simples.
- Não pode haver stubs nem respostas fixas. Também não pode haver relaxamento de verificações de segurança nem alteração do APK. O componente substituto declara a capacidade que oferece, conforme [Host Native First](../docs/compatibility/host-native-first.md) e o catálogo de [contratos](../docs/compatibility/contratos.md).

## Critérios de conclusão

- [ ] Inventariar, a partir da baseline do M06, os componentes internos exercitados pelos probes e pelos apps da AET-118. Para cada um, registrar contrato, consumidores, custo medido e referência upstream.
- [ ] Para cada candidato escolhido, registrar uma proposta com alternativas, consequências e condição de revisão. Registrar o diferencial contra a implementação upstream e as regressões que ele precisa manter.
- [ ] Executar o diferencial dos candidatos aprovados no Android de referência, no Aether com a implementação upstream e no Aether com a implementação nativa, sem contar casos não executados.
- [ ] Registrar em ADR as substituições aceitas, preservando a baseline M00 e a rota upstream como alternativa verificável.

[Roadmap](../docs/roadmap/roadmap.md#substituição-seletiva-de-componentes-internos) · [Auditoria M05/M06](../docs/research/fechamento-dependencias-m05-m06.md#investigação-futura)
