# AET-093 — Publicar código por MAP_JIT atrás de recurso experimental

**Estado** — Concluída como implementação experimental funcional, com validação de segurança incompleta. O recurso `jit-publication` fica desligado por padrão. O carregador por cópia anônima `RW` → `RX` continua a baseline e o controle. Produção, assinatura, entitlements e o ART em compilação permanecem inalterados. A implementação não é promovida para produção.

**Dependências** — [AET-092](092-publicacao-codigo-hardened-runtime.md). Consome a estratégia proposta ali. Não bloqueia a [AET-023](023-dex-interpretado.md). Alimenta a [AET-026](026-jit-memoria-executavel.md) e depende da [AET-038](038-isolamento-arquivos-e-rede.md) para a contenção de código não confiável.

## Entrega

Implementar a publicação de código por `MAP_JIT` com `allow-jit`, isolada atrás de um recurso de compilação, preservando o carregador atual como baseline e controle. Validar os contratos funcionais (segmentos, `MAP_FIXED`, relocações, RELRO, TLS, x18, syscall gates e o bootstrap Bionic completo) sob Hardened Runtime e App Sandbox. Medir desempenho, footprint e custo de chamada contra a cópia. Investigar o W^X por thread diante de código convidado não confiável, sem ampliar permissões permanentes nem alterar o ART.

## Critérios de conclusão

- [x] Isolar a publicação por `MAP_JIT` no recurso `jit-publication`, desligado por padrão, sem mudar o caminho atual.
- [x] Distinguir, na representação de memória, a proteção reportada pelo kernel, o mecanismo de publicação e a proteção efetiva por thread. A marca da região não é, sozinha, prova de W^X.
- [x] Validar os contratos funcionais nas duas variantes, inclusive o bootstrap Bionic, contra o Android de referência.
- [x] Executar os contratos sob Hardened Runtime + App Sandbox + `allow-jit`, com falha fechada e diagnóstica sem `allow-jit`.
- [x] Comparar desempenho, footprint, tempo de carga, primeira execução e custo de chamada entre cópia e `MAP_JIT`.
- [~] Investigar o W^X por thread com código nativo. **Inconclusiva**: registrada como limitação de segurança não resolvida, separada dos contratos funcionais.
- [x] Preservar as baselines anteriores e terminar com a baseline do M00 verificada.

## Implementação

O recurso `jit-publication` (em `Cargo.toml`, desligado por padrão) ativa `src/platform/macos/memory/jit.rs`. A publicação escreve o código numa região `MAP_JIT` nova e privada da thread, por `pthread_jit_write_with_callback_np` com um callback autorizado em `__DATA_CONST,__pth_jit_func`. O callback só aceita o pedido armado pela própria thread, o que impede que a primitiva de escrita sirva a um chamador com outro contexto. Em seguida, `mach_vm_remap` com cópia instala a região no destino fixo numa só operação — o kernel recusa compartilhar uma origem `MAP_JIT` —, preservando o mecanismo e a marca, e a origem é liberada. `Reservation::load` desvia para esse caminho ao publicar páginas `RX`; `install_rx` copia a origem `MAP_JIT` no endereço do convidado.

A representação de memória separa três conceitos (`src/platform/macos/memory/mod.rs` e `regions.rs`):

- `Region::protection` é a proteção crua reportada pelo kernel. Para `MAP_JIT`, é `rwx`.
- `Region::jit` registra o mecanismo de publicação, identificado pela marca da região. Sozinho, **não** prova W^X.
- `Region::effective_protection()` é a proteção que uma thread em modo de execução observa: `r-x` para o código publicado. É a proteção observável pelo convidado e a usada nas verificações de W^X do runner, da TLS e do processo. **Não** é fronteira contra código nativo hostil.

Nenhuma região `rwx` sem a marca reconhecida passa pela verificação de W^X.

## Resultado

Em 5 dez. 2026, no Apple M3 com macOS 27.0 (26A428), páginas de 16 KiB e SIP ativo. O roteiro `tests/differential/host/jit_publication.py` compila as duas variantes, assina cópias temporárias por perfil e executa os contratos funcionais e a investigação de segurança. [Saída completa](evidencias/093-publicacao-jit.txt)

### Contratos funcionais por perfil

As fixtures `probe`, `trap`, `elf-data`, `elf-reloc` (relocações e RELRO), `elf-import` e `elf-scs` (x18) e o bootstrap Bionic completo (`linux-worker`, 664 sítios TLS, `exit_group=40`) foram executadas nas duas variantes.

| Perfil | Variante | Fixtures ELF e bootstrap Bionic |
| --- | --- | --- |
| ad hoc | cópia | Todos passam; nenhuma região `MAP_JIT` |
| HR + `allow-jit` | cópia | `probe` encerrado por `SIGKILL` de assinatura; bootstrap morto na execução |
| HR + `allow-unsigned` (controle) | cópia | Todos passam |
| ad hoc | jit | Todos passam; código em `MAP_JIT`, efetivo `r-x` |
| HR (sem `allow-jit`) | jit | Falha fechada e diagnóstica: `MAP_JIT indisponível … exige com.apple.security.cs.allow-jit` |
| HR + `allow-jit` | jit | Todos passam |
| HR + `allow-jit` + `jit-write-allowlist` | jit | Todos passam |
| App Sandbox + HR + `allow-jit` | jit | Todos passam, com os recursos lidos do bundle |

Os casos de falha esperada preservam o contrato: escrita em `.text` e em RELRO terminam em `SIGBUS`; o `trap` da fixture, em `SIGTRAP`.

### Suíte diferencial contra o Android de referência

Com o recurso `jit-publication`, a suíte diferencial repetiu as 72 classificações esperadas: 61 equivalentes, 10 diferenças conhecidas e 1 divergência registrada, idênticas às da variante por cópia, caso a caso. O bootstrap Bionic passou, com o observador LLDB conferindo a marca `MAP_JIT` da região de código por `vmmap`, fora do processo. A proteção observável pelo convidado permaneceu `r-x`.

### Medições

11 rodadas intercaladas entre perfis. As medianas de carga, bootstrap e ponta a ponta têm variância alta num único host (as faixas mín–máx se sobrepõem entre as variantes), então não sustentam uma comparação fina; valem a ordem de grandeza e o footprint.

| Perfil | Carga do linker64 | Execução do bootstrap | Footprint de pico | RSS máximo |
| --- | --- | --- | --- | --- |
| cópia ad hoc | 9.7 ms | 36.6 ms | 11.7 MiB | 13.1 MiB |
| jit ad hoc | 22.2 ms | 48.7 ms | 12.4 MiB | 13.8 MiB |
| cópia HR + `allow-unsigned` | 7.8 ms | 28.9 ms | 12.3 MiB | 13.6 MiB |
| jit HR + `allow-jit` | 12.4 ms | 34.2 ms | 12.3 MiB | 13.6 MiB |

A chamada em regime foi medida por `driver arm64-bench`, que compara a mesma rotina ARM64 por dyld e pelo Aether na mesma rodada. A razão ELF/Mach-O ficou entre 0.9 e 1.1 nas duas variantes: depois de publicado, o código executa direto na CPU, sem diferença de custo entre cópia e `MAP_JIT`. O footprint da variante `MAP_JIT` ficou cerca de 0.5 MiB acima da cópia no bootstrap; a origem dessa diferença segue em aberto. Microbenchmarks isolados não reproduziram custo de footprint por 1 MiB publicado.

A comparação específica de publicação por tamanho, com 31 rodadas e Android 15/16 KiB em AVD/HVF, foi ampliada na [AET-103](103-publicacao-codigo-arm64.md). Ela complementa esta medição de bootstrap; não altera a validação inconclusiva de segurança nem o status experimental do recurso.

## Investigação de segurança (inconclusiva)

O W^X do `MAP_JIT` é por thread. A fixture `tests/differential/host/jit_window.c` executa experimentos que tentam alterar o código publicado por caminhos de código nativo, repetidos por perfil e classificados como estáveis ou inconclusivos. **Esta investigação não é um contrato funcional e não altera o status de saída do roteiro.** Ela documenta uma limitação, preservando os resultados, inclusive os desfavoráveis.

Observações:

- A gravação feita por outra thread enquanto a publicadora mantém a janela, e a execução ou escrita no modo trocado, terminam em `SIGBUS` de forma estável.
- Caminhos de código nativo que abrem a própria janela de escrita, por um callback autorizado chamado com outro contexto ou por alteração direta do modo por thread, conseguiram alterar o código em alguns perfis. Pelo menos um experimento é não determinístico entre execuções.
- O `jit-write-allowlist` eleva a barra: a alteração direta e os callbacks fora da lista encerram o processo.

**Conclusão registrada:** o W^X por thread do `MAP_JIT` não é uma fronteira de segurança contra código nativo hostil. A contenção de código convidado não confiável depende da separação de processo e do App Sandbox ([AET-038](038-isolamento-arquivos-e-rede.md)), ainda a validar. Por isso o recurso fica desligado por padrão e não é promovido.

## Limitações

- Assinatura apenas ad hoc. Developer ID, notarização, Gatekeeper com quarentena e validação de bibliotecas com o mesmo Team ID não foram testados.
- A validação de segurança do W^X por thread está incompleta e tem resultado inconclusivo.
- As medições são microbenchmarks num único host, com variância alta entre execuções; a comparação válida é a razão medida na mesma rodada.
- A estratégia de Mach-O assinado para componentes estáticos continua como hipótese de otimização futura, especialmente para compartilhar páginas entre processos. A arquitetura híbrida completa não foi implementada.

## Fronteira da prova

A prova cobre as fixtures próprias e o bootstrap Bionic fixado, nos perfis temporários listados. Não declara suporte seguro à execução de APKs de terceiros sob Hardened Runtime. O recurso é experimental; o caminho de produção permanece a cópia anônima `RW` → `RX` sem Hardened Runtime.

## Regressão

A suíte diferencial contra o Android de referência passou com as 72 classificações esperadas (61 equivalentes, 10 diferenças conhecidas, 1 divergência registrada), com hashes conferidos; as provas de ponteiro de thread e de relógio de CPU do ART também passaram. `cargo fmt --check` e `cargo clippy --all-targets` passaram nas duas variantes, com e sem o recurso.

Numa execução de `tests/verify.sh --android`, o passo de testes convencionais falhou em 130/131 por um teste instável preexistente (`mremap_moves_guest_pages_and_checks_the_source_first`, `"mremap fora do espaço do convidado"`). O teste passa isolado e em `--test-threads=1`, e os demais 131/131 passaram em reexecuções (duas de três). Essa instabilidade é anterior a esta tarefa e independe do recurso `jit-publication`; está registrada na [AET-094](094-testes-instaveis-intervalo.md). A baseline original não foi enfraquecida e nenhum caso foi contado como aprovado sem passar.
