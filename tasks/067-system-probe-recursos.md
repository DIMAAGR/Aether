# AET-067 — Comparar recursos e ambiente com o System Probe

**Estado** — Planejada.

**Dependências** — [AET-005](005-suite-diferencial.md) e [AET-011](011-entrada-processo-elf.md).

## Entrega

Fixtures próprias para exercitar arquivos, descritores, temporizadores e propriedades do ambiente que ainda não foram cobertos pelas provas de memória, threads e sinais.

## Critérios de conclusão

- [ ] Selecionar operações necessárias ao recorte e comparar retorno, `errno`, efeitos de arquivos e propriedades observadas com a referência.
- [ ] Verificar posse e fechamento de descritores, duração ou ordem de eventos de temporização quando forem relevantes, e uso concorrente nas operações escolhidas.
- [ ] Verificar acesso permitido dentro da área da fixture e negação de caminho fora dela no perfil testado. Reportar operações indisponíveis explicitamente.

[Marcos do Aether Probe](../docs/roadmap/roadmap.md#provas-incrementais)

## Sequência para o bootstrap

O primeiro consumidor observado no worker foi faccessat (48). O trace Android identifica a consulta a /dev/urandom. A resolução de descritores pode avançar com fixtures próprias. A AET-067 fornece um arquivo aberto com identidade, acesso e vida útil explícitos. A AET-015 usa esse recurso para mmap e controla o intervalo e suas proteções. A integração com o linker fica na AET-012. [ADR 012](../docs/decisions/decisoes.md#adr-012--proteções-de-dados-e-relro-no-espaço-convidado)
