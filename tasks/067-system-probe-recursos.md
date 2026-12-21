# AET-067 — Comparar recursos e ambiente com o System Probe

**Estado** — Concluída para o perfil do System Probe e do bootstrap Bionic da referência.

**Dependências** — [AET-005](005-suite-diferencial.md) e [AET-011](011-entrada-processo-elf.md).

## Entrega

Fixtures próprias para exercitar arquivos, descritores, temporizadores e propriedades do ambiente que ainda não foram cobertos pelas provas de memória, threads e sinais.

## Critérios de conclusão

- [x] Selecionar operações necessárias ao recorte e comparar retorno, `errno`, efeitos de arquivos e propriedades observadas com a referência.
- [x] Verificar posse e fechamento de descritores, duração ou ordem de eventos de temporização quando forem relevantes, e uso concorrente nas operações escolhidas.
- [x] Verificar acesso permitido dentro da área da fixture e negação de caminho fora dela no perfil testado. Reportar operações indisponíveis explicitamente.

[Marcos do Aether Probe](../docs/roadmap/roadmap.md#provas-incrementais)

## Sequência para o bootstrap

O primeiro consumidor observado no worker foi faccessat (48). O trace Android identifica a consulta a /dev/urandom. A resolução de descritores pode avançar com fixtures próprias. A AET-067 fornece um arquivo aberto com identidade, acesso e vida útil explícitos. A AET-015 usa esse recurso para mmap e controla o intervalo e suas proteções. A integração com o linker fica na AET-012. [ADR 012](../docs/decisions/decisoes.md#adr-012--proteções-de-dados-e-relro-no-espaço-convidado)

### Contrato exercitado

O compositor publica um arquivo regular já aberto com um nome explícito na sessão. A AET-067 resolve esse nome e administra `openat`, descritores, `close`, `read`, `pread64`, `fstat`, `F_GETFD` e `F_GETFL`. O diferencial confere tipo e tamanho, cursor por descritor, leitura posicional, erros depois do fechamento e as flags AArch64. O teste local também consulta um caminho real do host ausente das exportações e confirma a negação. A AET-015 recebe o arquivo por referência com posse durante `mmap`. Depois que o kernel mapeia o arquivo, o descritor pode ser fechado. [Roteiro](../tests/fixtures/linux-memory/file.txt) · [ABI AArch64 de fcntl](https://github.com/torvalds/linux/blob/v6.6/arch/arm64/include/uapi/asm/fcntl.h)

O worker publica os arquivos, diretórios e aliases consumidos pelo Bionic no namespace da sessão. O driver extrai os conteúdos da referência, confere o SHA-256 e captura `statfs` para as bibliotecas no Android. O linker usa os snapshots de propriedades e de configuração originais. A visão de `/proc/self/exe` aponta para a própria fixture. [Inventário publicado](../tests/differential/bionic-resources.txt)

A prova de entropia compara a consulta R_OK a /dev/urandom, caminho ausente, modo inválido, duas leituras de 40 bytes, tamanho zero e falhas de flags e destino. A verificação compara efeitos e comprimentos, sem publicar os bytes gerados. O macOS obtém entropia do próprio sistema. A consulta fica no namespace da sessão, com o recurso virtual dedicado a esse contrato. [Roteiro](../tests/fixtures/linux-memory/entropy.txt) · [Semântica Linux](https://github.com/torvalds/linux/blob/v6.6/drivers/char/random.c)

[Relatório diferencial do M02](../tests/differential/resultados/m02-contratos-android15-16k.json)

## Validação de encerramento

`resource_descriptor_lookup` compara `O_PATH`, metadados por nome e por descritor, `readlinkat` e truncamento. A abertura e a resolução de descritores são independentes do mapeamento. `resource_concurrent` confirma o cursor inicial e a leitura subsequente em dois descritores abertos simultaneamente para o mesmo arquivo, assim como a ordem e a passagem de tempo em duas consultas ao relógio monotônico. `entry_bionic` usa os arquivos exportados para chegar ao retorno 40. A compatibilidade cobre snapshots de propriedades. Alterações assíncronas via serviço de propriedades e acesso geral ao filesystem pertencem a outros perfis. [Diferencial M02](../tests/differential/resultados/m02-bootstrap-android15-16k.json)

## Complemento G11.17 (21/12)

[AET-169](evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano): fstat/fstatat do urandom/null virtuais localmente comprovados, EntropyMixer histórico atualiza semente no boot/shutdown sem erro de leitura, escrita negada preservada. Caso `resource_entropy_device` preparado e executado localmente, runner Android compilado; referência ainda não executada, roteiro `resource_entropy` anterior intacto.
