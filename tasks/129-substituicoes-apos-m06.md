# AET-129 — Avaliar outras substituições seletivas após M06

**Dependências** — M06, AET-043, recortes da AET-125 e casos iniciais da AET-118. Exclui janelas da AET-119.

**[Consolidação dos marcos](../docs/research/consolidacao-pos-m06.md)** — Separar exigências do app de infraestrutura de dispositivo nos demais serviços. Escolher por contrato entre preservar upstream, extrair biblioteca ou adaptar primitivas do host. Justificar candidatos por dependência, custo, isolamento ou manutenção.

**Aceite e reversão** — Anexar ABI, licença, chamadas, métricas de criação e repouso. Comparar erros e operações negadas com o controle, incluindo ausência de hardware. Reverter um adaptador sem alterar o APK ou desativar a política. Aplicar os controles comuns de segurança, lote e evidência do plano.

**Estado** — Condicional. Escopo posterior desmembrado da AET-119.

**Marco** — [M16 · Web e integração final](../docs/roadmap/roadmap.md#provas-incrementais)


A decisão de autoridade de janelas foi tomada no ADR 066. Esta tarefa cobre outros candidatos e extensões motivadas por custo. Manter os precedentes de serviços ligados ao kernel dos ADRs 027 a 029. Registrar ABI, licenças, dependências, custo de manutenção, recuperação e retorno ao upstream por candidato.

## Pergunta

O APK do usuário continua original: DEX, recursos, bibliotecas nativas e assinatura. A infraestrutura que oferece os contratos de que ele depende não precisa rodar como código Android interpretado. Esta tarefa avalia quais componentes internos do sistema podem ser oferecidos por serviços e bibliotecas nativos do Aether com o mesmo contrato observável. Exemplos são serviços Java do SystemServer, daemons e bibliotecas de plataforma.

## Recorte

- A implementação upstream continua como referência diferencial de cada componente avaliado. Uma substituição só é aceita com diferencial que mostre o mesmo comportamento observável pelo app, inclusive erros, permissões e casos negados.
- Cada candidato é escolhido por medição: custo de inicialização, memória, latência, superfície de manutenção ou ganho de integração com o host. Não basta ser componente AOSP nem ser de implementação simples.
- Não pode haver stubs nem respostas fixas. Também não pode haver relaxamento de verificações de segurança nem alteração do APK. O componente substituto declara a capacidade que oferece, conforme [Host Native First](../docs/compatibility/host-native-first.md) e o catálogo de [contratos](../docs/compatibility/contratos.md).

## Critérios de conclusão

- [ ] Inventariar, a partir da baseline do M06, os componentes internos exercitados pelos probes e pelos apps da AET-118. Para cada um, registrar contrato, consumidores, custo medido e referência upstream.
- [ ] Para cada candidato escolhido, registrar uma proposta com alternativas, consequências e condição de revisão. Registrar o diferencial contra a implementação upstream e as regressões que ele precisa manter.
- [ ] Executar o diferencial dos candidatos aprovados no Android de referência, no Aether com a implementação upstream e no Aether com a implementação nativa, sem contar casos não executados.
- [ ] Registrar em ADR as substituições aceitas, preservando a baseline M00 e a rota upstream como alternativa verificável.

[Roadmap](../docs/roadmap/roadmap.md#substituição-seletiva-de-componentes-internos) · [Auditoria M05/M06](../docs/research/fechamento-dependencias-m05-m06.md#investigação-futura)
