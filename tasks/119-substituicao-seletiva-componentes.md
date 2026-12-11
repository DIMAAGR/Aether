# AET-119 — Avaliar a substituição seletiva de componentes internos Android por implementações nativas do Aether

**Estado** — Condicional. É uma investigação arquitetural que começa depois do M06. Antes disso, só vale a exceção descrita no recorte.

**Dependências** — [AET-032](032-superficie-2d-macos.md), [AET-033](033-entrada-e-foco.md), [AET-069](069-fixture-visual-probe.md) e [AET-039](039-identidade-e-isolamento-ipc.md), isto é, o M06 concluído. A [AET-118](118-android-native-stabilization.md) fornece os fluxos e os oráculos que cada avaliação reaproveita.

**Origem** — Pedido do mantenedor em 9 dez. 2026, durante a [auditoria de fechamento AOSP do M05 e do M06](../docs/research/fechamento-dependencias-m05-m06.md).

## Pergunta

O APK do usuário continua original: DEX, recursos, bibliotecas nativas e assinatura. A infraestrutura que oferece os contratos de que ele depende não precisa rodar como código Android interpretado. Esta tarefa avalia quais componentes internos do sistema podem ser oferecidos por serviços e bibliotecas nativos do Aether com o mesmo contrato observável. Exemplos são serviços Java do SystemServer, daemons e bibliotecas de plataforma.

## Recorte

- O trabalho atual do M05 e do M06 roda as implementações upstream: SystemServer Google, módulos APEX r1 e bibliotecas da imagem. Ele estabelece a baseline funcional desta avaliação. Em geral, nenhuma tarefa anterior antecipa uma substituição. A exceção é um componente fortemente dependente do kernel Linux, nas condições do [ADR 028](../docs/decisions/decisoes.md#adr-028--lmkd-da-sessão-em-rust-e-serviços-ligados-ao-kernel-linux). Hoje são três: o `installd`, pelo [ADR 027](../docs/decisions/decisoes.md#adr-027--installd-da-sessão-em-rust), o `lmkd` e o HAL de bateria, pelo [ADR 029](../docs/decisions/decisoes.md#adr-029--hal-de-bateria-da-sessão-em-rust).
- A implementação upstream continua como referência diferencial de cada componente avaliado. Uma substituição só é aceita com diferencial que mostre o mesmo comportamento observável pelo app, inclusive erros, permissões e casos negados.
- Cada candidato é escolhido por medição: custo de inicialização, memória, latência, superfície de manutenção ou ganho de integração com o host. Não basta ser componente AOSP nem ser de implementação simples.
- Não pode haver stubs nem respostas fixas. Também não pode haver relaxamento de verificações de segurança nem alteração do APK. O componente substituto declara a capacidade que oferece, conforme [Host Native First](../docs/compatibility/host-native-first.md) e o catálogo de [contratos](../docs/compatibility/contratos.md).

## Critérios de conclusão

- [ ] Inventariar, a partir da baseline do M06, os componentes internos exercitados pelos probes e pelos apps da AET-118. Para cada um, registrar contrato, consumidores, custo medido e referência upstream.
- [ ] Para cada candidato escolhido, registrar uma proposta com alternativas, consequências e condição de revisão. Registrar o diferencial contra a implementação upstream e as regressões que ele precisa manter.
- [ ] Executar o diferencial dos candidatos aprovados no Android de referência, no Aether com a implementação upstream e no Aether com a implementação nativa, sem contar casos não executados.
- [ ] Registrar em ADR as substituições aceitas, preservando a baseline M00 e a rota upstream como alternativa verificável.

[Roadmap](../docs/roadmap/roadmap.md#substituição-seletiva-de-componentes-internos) · [Auditoria M05/M06](../docs/research/fechamento-dependencias-m05-m06.md#investigação-futura)
