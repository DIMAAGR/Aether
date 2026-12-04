# AET-067 — Comparar recursos e ambiente com o System Probe

**Estado** — Em andamento. Descritores de arquivos regulares somente leitura alimentam os primeiros casos de mmap de arquivo.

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

### Contrato exercitado

O compositor publica um arquivo regular já aberto com um nome explícito na sessão. A AET-067 resolve esse nome e administra `openat`, descritores, `close`, `read`, `pread64`, `fstat`, `F_GETFD` e `F_GETFL`. O diferencial confere tipo e tamanho, cursor por descritor, leitura posicional, erros depois do fechamento e as flags AArch64. O teste local também consulta um caminho real do host ausente das exportações e confirma a negação. A AET-015 recebe o arquivo por referência com posse durante `mmap`. Depois que o kernel mapeia o arquivo, o descritor pode ser fechado. [Roteiro](../tests/fixtures/linux-memory/file.txt) · [ABI AArch64 de fcntl](https://github.com/torvalds/linux/blob/v6.6/arch/arm64/include/uapi/asm/fcntl.h)

Continuam pendentes os caminhos e descritores efetivamente usados pelo linker, a concorrência no contrato de arquivos e as propriedades do ambiente. Os testes atuais usam uma publicação explícita no processo de prova.

A prova de entropia compara a consulta R_OK a /dev/urandom, caminho ausente, modo inválido, duas leituras de 40 bytes, tamanho zero e falhas de flags e destino. A verificação compara efeitos e comprimentos, sem publicar os bytes gerados. O macOS obtém entropia do próprio sistema. A consulta fica no namespace da sessão, com o recurso virtual dedicado a esse contrato. [Roteiro](../tests/fixtures/linux-memory/entropy.txt) · [Semântica Linux](https://github.com/torvalds/linux/blob/v6.6/drivers/char/random.c)

[Relatório diferencial do M02](../tests/differential/resultados/m02-contratos-android15-16k.json)
