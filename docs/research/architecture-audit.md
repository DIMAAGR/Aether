# Auditoria arquitetural do QuickCore

**Base de decisão — `main` em `577c10cd18510dde23d3d1bd210734626765726c`, 6 dez. 2026.** A composição do probe e a supervisão já têm dono em `core/app`. As duas fronteiras que mais limitam a evolução são o contrato binário entre as pontes ARM64 e Linux e o ciclo de vida das páginas que Linux pode observar e proteger. A primeira já funciona com ligação direta. A segunda usa o término do worker como parte do contrato. Criar um serviço central para qualquer delas mudaria o custo ou a responsabilidade antes de resolver o problema identificado. [Proposta](architecture-proposal.md) · [Migração](architecture-migration.md)

As localizações e conclusões referem-se à revisão de origem. Links relativos de módulos movidos acompanham o caminho atual do mesmo fonte. A direção adotada depois da auditoria está no [ADR 017](../decisions/decisoes.md#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore).

## Base, método e alcance

A inspeção começou na branch experimental limpa em `04c3bc0`. A pedido do mantenedor, a base final é `main`, alinhada à referência local `origin/main`. Os commits têm a **mesma árvore** `b64a8b4130bdd0761100793aebb6c6ae38b89053`. Por isso as linhas, símbolos, fixtures e configuração de compilação abaixo são os mesmos. A unidade de análise é cada um dos 79 arquivos rastreados sob `src/` (72 Rust, seis Assembly e uma tabela). A leitura cruzou corpos de funções, pontos de chamada, condições de compilação, símbolos de link, oráculos e consumidores em outros crates de teste. O inventário ao fim inclui também o código sob `cfg(test)`. As medições de desempenho citadas são históricas. [Taxonomia](../../RULES.md) · [QGK, incluindo o diagnóstico histórico de M00](../architecture/qgk.md) · [Arquitetura](../architecture/arquitetura.md)

| Evidência | Resultado e limite |
| --- | --- |
| Execução convencional em macOS 27.0 (26A428), ARM64, página 16384, Rust/Cargo 1.100.1, NDK r28c | M00 com as seis identidades conferidas, `fmt`, Clippy com avisos negados, 133/133 testes Rust e 30/30 da receita ART. APK `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154`. Verificador e lista de oráculos no [M00](../engineering/baseline-m00.md). |
| Mesma árvore, `cargo test --locked --features jit-publication` | 139 aprovados, zero ignorados. Exercita a feature no build local. A segurança sob diferentes perfis de assinatura tem uma prova própria. [AET-093](../../tasks/093-publicacao-jit-experimental.md) |
| Build release do driver `differential` sem execução | O Mach-O contém as cinco definições Rust e as cinco chamadas diretas descritas abaixo. Esta inspeção prova resolução de símbolos no driver. |
| Android, Bionic, ART e desempenho | Usamos as classificações e amostras versionadas. AET-103 registra 72/72 classificações esperadas, das quais 61 equivalentes, dez diferenças conhecidas e uma divergência. Os testes Android e os benchmarks não foram repetidos nesta auditoria documental. [Diferencial M03](../../tests/differential/resultados/m03-native-android15-16k.json) · [AET-103](../../tasks/103-publicacao-codigo-arm64.md) |

O quadro marca AET-023/024 concluídas e o painel apresenta M03 com três de três tarefas. O roadmap ainda exige comparação de falhas de resolução DEX para fechar o marco. JNI, Framework e Binder são consumidores futuros. O diagnóstico usa a capacidade comprovada com a APEX fixada e conserva essa pendência. [Quadro](../../tasks/README.md) · [M03](../../MARCOS.md#m03--managed-runtime--100) · [Critério do M03](../roadmap/roadmap.md#ordem-de-entrega-do-m03)

Na execução final em `main`, o verificador terminou com status 0 e reproduziu o APK de referência. As execuções brutas de M00 e da variante Cargo experimental estão em `~/.local/share/aether-context-tools/logs/run-20261206-213122.zCXqZs5E/` e `run-20261206-212443.snbcjn77/`, respectivamente. O build de M00 usou a máscara original capturada do chamador. O ambiente desta sessão não expôs contagem de tokens do modelo, uso de cache de inferência ou custo faturado.

## Achados em ordem de prioridade

| Prioridade e natureza | Evidência e consequência |
| --- | --- |
| Alta para a próxima mudança de ABI · dependência comprovada | O grafo de imports Rust esconde cinco chamadas do assembly de plataforma para definições Linux. Renomear símbolos ou dividir a unidade de link pode quebrar o worker mesmo com visibilidade Rust válida. O link release e a inspeção abaixo delimitam o contrato. |
| Alta antes de reutilizar workers · hipótese condicionada a uma mudança de modelo | Autorizar páginas, inscrevê-las para sinais e manter as reservas vivas são efeitos distintos. Há falhas intermediárias que terminam o processo hoje. Reaproveitar o mesmo espaço após elas requer retirada explícita e coordenação de threads. [Publicação](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L24) · [Worker](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/process.rs#L382) |
| Alta para portabilidade · acoplamento comprovado | O handler Linux constrói o frame AArch64 e lê/escreve `libc::ucontext_t`, `__ss`, `__ns`, `__es` do Darwin. O backend já cuida de `sigaction` e altstack. Uma futura mudança de layout do host alcança hoje o módulo que define a ABI convidada. [Linux](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/signals.rs#L453) · [Darwin](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/platforms/macos/signals.rs#L64) |
| Média · coesão | `linux::syscall` tem um discriminante estático apropriado. No mesmo arquivo, `write_stat` codifica offsets de stat, `clock_gettime` prepara timestamps, `read` coordena dois locks e os handlers C cobrem saída do worker. Cada grupo tem oráculos e motivos diferentes para mudar. [Relógio](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L277) · [Metadados](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L435) · [Dispatcher](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L544) |
| Média · fronteira comprovada | `AddressSpace` contém o mapa de posse e pinagem, mas `views` produz diretamente `procfs::Map` e `Node::render` recebe `AddressSpace`. Há dependência nos dois sentidos entre módulos irmãos. O pico RSS é estado mutável até durante diagnóstico. [Produtor](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L184) · [Consumidor](../../src/subsystems/linux/procfs.rs#L50) |
| Média · tipos e identidade | `ImagePage.address` e o SP são `usize`, os endereços ELF e offsets de arquivo usam `u64`, e `Reservation::load` recebe intervalos relativos à reserva. O contrato de `LoadedImage::call` exige que o símbolo venha da mesma imagem. Tipos que indiquem a unidade ajudam na conversão. Por si sós, eles não comprovam proveniência, posse nem permissões. [ELF](../../src/subsystems/execution/elf/mod.rs#L67) · [Loader](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/loader.rs#L276) · [Reserva](../../src/platforms/macos/memory/mod.rs#L226) |
| Média · trabalho duplicado comprovado | `probe_apk` chama `inspect` e depois `extract_native_library`, que reconstrói o diretório ZIP e lê a entrada de novo. Para conteúdo armazenado, `Cow` pode emprestar os bytes, mas a validação/CRC volta a ocorrer. Entrada deflacionada pode ser descomprimida duas vezes. `doctor` já usa o visitante na inspeção. A economia de tempo e o custo de reter um buffer exigem medida. [Probe](../../src/core/app/probe.rs#L70) · [Pacote](../../src/subsystems/android/package/mod.rs#L180) · [ZIP](../../src/shared/codecs/zip/mod.rs#L172) |
| Média · fronteira de compatibilidade pública | A biblioteca reexporta módulos inteiros; o driver externo importa `linux::syscall`, `execution::process`, estratégias TLS e entradas de fixture, inclusive `#[doc(hidden)]`. Um nome oculto do rustdoc continua chamável. A CLI é apenas um dos consumidores. [Fachada](../../src/lib.rs#L14) · [Driver](../../tests/differential/process_entry.rs#L62) · [Syscalls diferenciais](../../tests/differential/linux_memory.rs#L1) |
| Baixa · preferência de organização | Trocar `cli` por `interfaces/cli` ou pluralizar `platform` tem pouco efeito no acoplamento. Há caminhos físicos usados por scripts de certificação e benchmarks. [Inventário ART no harness](../../tests/differential/art-high-heap-apex.py#L59) · [Hash do fonte do benchmark](../../tests/differential/host/publication_benchmark.py#L635) |

## A ponte estática ARM64 → Linux

Existem três direções. **Na compilação Rust**, Linux consome primitivas de plataforma. **No link Mach-O**, `global_asm!` incorpora `slot.S` no backend e o montador emite referências a funções C-ABI definidas em módulos privados de Linux. **Na execução**, a preparação escolhe uma ponte para o sítio admitido e grava seu endereço no literal do stub. O caminho contém um ramo do sítio ao stub, a chamada pelo literal já resolvido e, na ponte, um `bl` para a definição ligada. É importante contar a indireção que já faz parte da ABI para detectar qualquer indireção adicional. [Inclusão e declarações](../../src/platforms/macos/thread_pointer/mod.rs#L23) · [Stub](../../src/platforms/macos/thread_pointer/mod.rs#L58) · [Seleção antes de RX](../../src/platforms/macos/thread_pointer/mod.rs#L322)

| Chamador em `slot.S` | Definição Rust, ABI C no host | Contrato observável |
| --- | --- | --- |
| `_aether_linux_svc_bridge`, linha 45 | `aether_linux_svc(*const [u64; 9]) -> i64`, [Linux, linha 654](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L654) | x0 aponta à cópia contígua x0…x8 na pilha válida durante a chamada. x8 escolhe o número AArch64, x0…x5 são os argumentos. Resultado ou `-errno` é escrito no slot de x0. `exit_group` termina o worker. |
| Mesma ponte, linha 50, caminho de saída de thread | `aether_linux_exit_thread_frame(*const [u64; 9]) -> usize`, [threads, linha 239](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/threads.rs#L239) | Devolve o frame Darwin da thread para `_aether_linux_leave_thread`. A thread inicial sem esse frame segue a regra explícita de saída do worker. |
| `_aether_linux_clone_bridge`, linha 60 | `aether_linux_clone(*const [u64; 9], usize) -> i64`, [Linux, linha 685](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L685) | x1 é a continuação RX derivada do stub admitido. Pai recebe TID/retorno Linux. Filho entra com SP dedicado, TLS acoplado e x0 zero. A continuação depende também do layout emitido pelo gerador. |
| `_aether_linux_teardown_bridge`, linha 64 | `aether_linux_teardown_frame(*const [u64; 9]) -> usize`, [threads, linha 225](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/threads.rs#L225) | Consome o frame salvo e registra a faixa de pilha para liberar depois da restauração do SP Darwin. A saída exige identidade da faixa da própria thread. |
| `_aether_linux_enter_thread`, linha 133 | `aether_linux_set_thread_frame(usize)`, [threads, linha 220](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/threads.rs#L220) | Registra o frame da thread hospedeira antes da troca de SP. A saída restaura o estado salvo e retorna à closure Rust que detém `Attachment`. |

O quadro comum reserva 688 bytes além do par x29/LR, com SP alinhado a 16. O stub cuida de x16 e LR originais. A ponte conserva os registradores que salva, Q0…Q31, NZCV, FPCR e FPSR. O frame de entrada da thread tem 176 bytes, incluindo x19…x28 e d8…d15. O x18 físico é reservado ao Darwin; as operações convidadas autorizadas usam a célula lógica. A mesma macro gera a ponte TLS de referência e a de x18. `_aether_current_tls_cell` vem de `cell.S` e `_aether_x18_cell` de `x18.rs`; esses dois símbolos pertencem ao backend. O TLS de produção usa o thunk TLV selecionado na carga. [Quadros e retornos](../../src/platforms/macos/thread_pointer/slot.S#L5) · [Célula TLS](../../src/platforms/macos/thread_pointer/cell.S#L19) · [x18](../../src/platforms/macos/thread_pointer/x18.rs#L7) · [Estratégia](../../src/platforms/macos/thread_pointer/strategy.rs#L37)

**Verificação binária.** No driver próprio de `cargo test --locked --release --test differential --no-run`, `nm -m` encontrou os cinco destinos em `(__TEXT,__text) external`, as três pontes e a entrada de thread como antigos `private external`, e o retorno comum como símbolo local. A desmontagem confirmou `bl` direto nos cinco pontos. Registros locais de build, símbolos e desmontagem sob `~/.local/share/aether-context-tools/logs/`: `run-20261206-212732.2EcyMjPQ`, `run-20261206-212749.LQxqF7qW` e `run-20261206-212750.nCyHVh3U`. Essa evidência corresponde ao driver que realmente usa as pontes. Otimização e remoção de código sem uso podem produzir outra tabela na CLI.

O prefixo `_` pertence à grafia Mach-O do símbolo C. Cada definição Rust usa `extern "C"` e `#[unsafe(no_mangle)]`; a visibilidade `pub` no Rust não é o mecanismo que garante o vínculo. O linker precisa de uma única definição compatível para cada referência viva, com o mesmo alvo, nome e conjunto de features. Ele resolve nomes, mas não verifica a assinatura Rust, o layout dos frames nem a continuação de clone. Mover a inclusão para outro módulo é viável em princípio; duplicar `global_asm!`, retirar o objeto que fornece os handlers, ou mudar o layout do stub sem mudar a ponte compromete o contrato. A solução inicial é preservar as chamadas concretas e dar dono e verificação ao vínculo. [Alternativas de ligação](architecture-proposal.md#ligação-estática-da-ponte)

## Quem possui as páginas publicadas

| Caminho | Quem possui o recurso | Como termina ou falha |
| --- | --- | --- |
| `call` / Native Probe | `LoadedImage` possui `Reservation` e, quando aplicável, o provedor folha. A imagem validada empresta os bytes durante a carga. | Relocações em RW, selamento RELRO, inicializadores em ordem, chamada, finalizadores em ordem inversa e `release(self)`. Em erro de binding há liberação observável. `Reservation::unmap` marca sucesso antes de consultar a VM, evitando liberação dupla se a consulta posterior falhar. `Drop` tenta liberar e aborta diante de falha irrecuperável. [Loader](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/loader.rs#L68) · [Reserva](../../src/platforms/macos/memory/mod.rs#L367) |
| Imagem inicial do PIE/intérprete e pilha no bootstrap | `probe_impl` mantém as reservas de app, linker e pilha. Linux recebe `Vec<ImagePage>` com endereços, propósito, dados de backing e SP, sob contrato `unsafe` de validade até o fim da sessão. Os metadados descrevem páginas autorizadas; não transferem a propriedade dos mapeamentos. | Caminho cooperativo retorna e libera três reservas. O worker Bionic publica metadados e salta para o linker com `options(noreturn)`. `_exit`, sinal fatal ou encerramento pelo supervisor fazem o kernel recolher os recursos do processo. Os destrutores Rust desse caminho não participam dessa garantia. [Entrada](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/process.rs#L428) · [Contrato](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L24) · [Saída](../../src/platforms/macos/process.rs#L66) |
| `mmap` de arquivo executável pelo linker | `AddressSpace.owned` registra o destino fixo autorizado; `publish_fixed_code` prepara uma imagem temporária e devolve a reserva opcional de stubs. `Mapping.aux` retém essa reserva via `Arc`. Na divisão de uma faixa, os fragmentos sobreviventes retêm o backing necessário. | Após instalar a janela, o código atualiza o mapa e as faixas de sinais. O caminho de `munmap` autorizado desmapeia trechos, retira metadados e inscrições. A thread precisa terminar de usar a região antes da retirada. [Publicador](../../src/platforms/macos/thread_pointer/library.rs#L49) · [Registro](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L659) · [Divisão](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L510) · [Liberação](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L1020) |
| VM do host e `MAP_JIT` experimental | A reserva possui o destino. Na variante experimental, `Source` possui a origem temporária, o callback recebe pedido armado por thread e o remapeamento produz uma cópia. | A publicação valida a proteção do destino e invalida o cache de instruções. Inconsistência após substituir o destino é fatal. O guard da origem libera sua própria região. Código já em execução e revogação de gerações exigiriam um protocolo adicional. [Implementação](../../src/platforms/macos/memory/jit.rs#L37) · [Contrato de remapeamento](../../src/platforms/macos/memory/anonymous.rs#L175) |

**Falha parcial na revisão histórica.** `AddressSpace::publish_image` chama `signals::add_code` para cada grupo contíguo e só depois instala `self.image`. A tabela admite 128 faixas. Uma falha posterior no laço pode deixar grupos anteriores inscritos. A fachada instala a imagem antes de validar o SP. No caminho RX fixo, o registro de sinais vem depois de instalar o destino e alterar `owned`. Nenhuma dessas três sequências fornece rollback completo para uma tentativa subsequente no mesmo processo. A auditoria verificou a ordem e os retornos no código. Não observou falha de uma fixture suportada nem reproduziu uma sessão persistente. [Publicação e SP](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L27) · [Laço](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L305) · [Capacidade e retirada](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/signals.rs#L160) · [RX fixo](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L665)

A AET-030 verificou a saturação no boot e atualizou a tabela para 512 faixas. O caminho inicial valida SP e capacidade antes de publicar e o caminho fixo RX confere disponibilidade antes de mapear. A retirada de um trecho conserva as extremidades e restaura os metadados se o desmapeamento falhar. A leitura pelo handler confere a geração e não espera pelo escritor. [Resultado e evidências](../../tasks/030-inicializacao-sessao.md#capacidade-das-faixas-executáveis)

**Publicação física e observação.** O backend convencional usa páginas temporariamente RW e depois RX. Com a feature experimental, a tag e as proteções brutas alimentam `Region::effective_protection`; o texto `r-x` é uma interpretação do mecanismo por thread. O sucesso dessa consulta e dos seis testes adicionais da feature não estabelece segurança diante de código nativo não confiável. `Source::drop` recolhe a origem temporária e a reserva continua dona do destino. Nenhuma das duas operações retira a autorização Linux ou constitui um protocolo para substituir código que outra thread pode estar executando. [Proteções observadas](../../src/platforms/macos/memory/mod.rs#L89) · [Teste experimental](../../tasks/093-publicacao-jit-experimental.md)

**Isolamento e reúso.** Um convidado por worker é o escopo intencional. O bootstrap exige entrada em filho dedicado inicialmente com uma thread; o perfil Bionic pode criar outras durante a execução. `Attachment::drop` desfaz associação, pinagem, clear_child_tid e wake nos caminhos previstos. O frame permite retirar a pilha convidada depois de voltar à pilha Darwin. `SPACE`, `FILES`, ações, filas de espera e o cwd pertencem ao processo ou às threads. Restaurar a célula TLV de uma thread não reinicializa esses recursos. O supervisor mata e recolhe o filho no timeout, o que contém falhas. Uma sessão lógica dentro de um worker compartilhado precisaria provar parada de threads, retirada das faixas que o handler lê sem locks, fechamento de descritores e restauração de todas as visões antes de reutilizar endereços. Essa capacidade tem custo e autorização próprios. [Threads](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/threads.rs#L93) · [TLV](../../src/platforms/macos/thread_pointer/mod.rs#L273) · [Estado do processo](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/runtime.rs#L9) · [Supervisor](https://github.com/DIMAAGR/Aether/blob/577c10c/src/core/app/supervisor.rs#L76) · [Alternativas](architecture-proposal.md#ciclo-de-vida-das-páginas)

## Contratos que orientam a decisão

- **Erros.** `ElfError`, `ApkError`, `LoadError`, `RunnerError` e `ProbeError` conservam o contexto até a classificação da CLI. `FailureClass` é uma projeção pequena. `Ok(-errno)` representa resultado que o convidado pode consumir. `Err(Pending)` interrompe um caminho fora do contrato. Em memória, `host(io::Error)` registra a causa no stderr, mas entrega um `Pending` estático; o chamador perde o erro estruturado. `abort` indica invariante irrecuperável em caminhos de VM. Uma mudança nessa política exige tarefa comportamental e comparação dos status e diagnósticos. [Linux](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L153) · [Runner](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/runner.rs#L23) · [CLI](../../src/interfaces/cli/exit.rs#L8)
- **Constantes.** KiB/MiB são unidades globais. A página ELF de 16 KiB governa admissão; a página Linux governa syscalls e auxv; alinhamento de biblioteca no APK governa offsets ZIP; `page_size()` consulta o host. Podem coincidir em valor e divergir em evolução. Tags ELF, precedência de flags Linux, índices auxv, IDs de recursos AXML, opcodes, offsets dos frames, sabores Mach e a marca JIT pertencem ao contrato que os interpreta. Nomear números de syscall e offsets repetidos no dono melhora revisão; a lista de constantes por arquivo está no inventário. [ELF](../../src/subsystems/execution/elf/mod.rs#L29) · [Linux](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs#L23) · [APK](../../src/subsystems/android/package/mod.rs#L35) · [Host](../../src/platforms/macos/memory/mod.rs#L129)
- **Custos.** O dispatcher usa `match`, mas `read` segura `SPACE` e `FILES` durante a materialização do ProcFS e a cópia; `streams::write` libera os guards antes da escrita no host. `residency` ordena faixas e aloca buffer por snapshot. Há custos observáveis no código e uma hipótese de contenção, ainda sem atribuição temporal. O ELF já resolve e liga antes da chamada. Uma consulta central, contador de referência ou lock por acesso TLS contraria a estratégia medida na AET-090. [Leitura](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs#L509) · [Streams](../../src/subsystems/linux/streams.rs#L11) · [TLS](../../tasks/090-otimizacao-tls.md#resultados)
- **Cobertura e limites.** O ART interpretado de heap alto, as referências comprimidas, as barreiras, o GC móvel e a recuperação de objetos grandes têm seu código e evidências no componente ART, nos patches 0001…0004, na receita e nas provas DEX. O Rust fornece carregamento, recursos e observação necessários. AET-091 cobre x18 lógico em sítios auditados e a recusa da sequência SCS fora do perfil. AET-092/093 tratam dos mecanismos de publicação e dos limites de segurança. AET-103 mede publicação sintética, inclusive sob AVD/HVF. [ART](../../tasks/023-dex-interpretado.md) · [Heap](../engineering/baseline-heap-art.md) · [x18](../../tasks/091-x18-e-shadow-call-stack.md) · [Publicação](../../tasks/103-publicacao-codigo-arm64.md)
- **Documentos e oráculos.** ADRs 001, 004–006 e 008–010 delimitam upstream, perfil e interfaces. ADRs 002, 003 e 007 contêm propostas parcialmente materializadas. ADRs 011–016 registram TLS, RELRO, x18/sinais, SVC, heap e ProcFS/threads. A seção histórica do QGK cita linhas de M00; hoje o supervisor usa a fachada de plataforma, ELF possui ciclo init/fini e `release` usa `mapped`. A matriz, o grafo e R01/R02/R03/R04/R06/R08/R12/R13 delimitam as conclusões. [ADRs](../decisions/decisoes.md) · [Matriz](../compatibility/matriz.md) · [Grafo](../compatibility/componentes.md) · [Riscos](registro.md)

## Testes, scripts, artefatos e experimentos

| Ensaio | Como chega ao código e o que discrimina |
| --- | --- |
| Unitários e integrações | Os testes junto aos módulos verificam parsing, aritmética, posse, proteção e ABI. Os alvos CLI executam o binário e validam status, linhas de progresso, sinal, timeout, retorno e hashes. Os casos de imports, relocação, segmentos e lifecycle exercitam o loader real. O comparador inclui o driver em seu próprio crate para testar o oráculo sem ADB. [Auxiliares](../../tests/common/mod.rs) · [Comparador](../../tests/comparator.rs) |
| Diferencial Android | O script prepara artefatos e confere a referência; o manifesto fixa os casos. O driver usa filhos especializados para ABI, TLS, entradas PIE, Linux memory/threads, signal_context e M03; o runner de referência em C executa as operações no Android. Captura status, saídas, hashes, liberação e divergências individualmente. [Script](../../tests/differential/run.sh) · [Driver](../../tests/differential/main.rs) · [Manifesto](../../tests/differential/cases.tsv) · [Referência C](../../tests/differential/runner/aether_ref.c) |
| Bionic e ART | O harness publica arquivos por identidade, aliases, namespaces e metadados. O fluxo M03 prepara argumentos e executa o launcher ART via worker; uma API pública de harness pode ser a única chamadora de uma entrada de produção. Os scripts de snapshot, auditoria e referência, a receita Colab e seus testes conservam identidades, quatro patches e exportações distintas. [Recursos](../../tests/differential/bionic_resources.rs) · [M03](../../tests/differential/m03.rs) · [Export](../../tests/differential/art-high-heap-apex.py) · [Receita](../../tests/fixtures/dex-probe/art_high_heap/COLAB.md) |
| Segurança e medições | AET-037/092/093 separam políticas do host, funcionamento sob assinatura e resultados inconclusivos. AET-042 mede o mesmo payload ARM64 em ELF e Mach-O. AET-090 separa preparo, TLV, ponte e variantes. AET-103 usa benchmark unitário explicitamente ignorado/opt-in e driver Python. AET-094 mantém isolamento por teste e verifica que a criança realmente executou um caso. [Scripts do host](../../tests/differential/host) · [Heap ART](../engineering/baseline-heap-art.md) · [AET-094](../../tasks/094-testes-instaveis-intervalo.md) |
| Contratos de diagnóstico e falha parcial | O runner escreve progresso enquanto a imagem vive; o comparador interpreta esses textos. O supervisor drena os pipes antes de devolver stdout/stderr. As falhas de escrita descartadas pelo runner e a possibilidade de erro no recolhimento merecem tarefa própria se o relatório passar a protocolo de sessão. A auditoria histórica documenta essas condições. [Runner](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/runner.rs#L108) · [Supervisor](https://github.com/DIMAAGR/Aether/blob/577c10c/src/core/app/supervisor.rs#L61) · [Revisão anterior](../engineering/revisao-execucao.md) |

## Inventário dos 79 arquivos

Os grupos abaixo usam os caminhos da árvore auditada. Cada linha descreve responsabilidade, estado ou posse e oráculo associado. Os blocos expansíveis indicam declarações e locais de revisão. O número após um nome é a linha em `577c10c`. `+` indica `pub` textual, `~` indica visibilidade restrita, ausência de marca indica declaração privada ou item de impl/FFI. A visibilidade efetiva depende da cadeia de módulos e dos reexports em `lib.rs`. As dependências listam imports e caminhos qualificados relevantes, incluindo testes locais. Uma declaração `extern` importada descreve um vínculo, não um corpo Rust. Os locais de `unsafe` incluem atributos e assinaturas. As constantes listadas são as nomeadas; números literais sensíveis aparecem na análise de ABI e na classificação de constantes.

### Entradas e CLI

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [cli/args.rs](../../src/interfaces/cli/args.rs) | Converte argumentos, timeout e alvo nos valores de Request. Aplica o limite de aridade da ABI e rejeita uso inválido antes de criar o filho. | CLI, probe, supervisor e comparador |
| [cli/call.rs](../../src/interfaces/cli/call.rs) | Transforma Request na invocação do executável e interpreta Termination no pai. No filho, trava stdout e encaminha a Invocation ao runner/probe. A saída parcial cruza um pipe. | CLI, probe, supervisor e comparador |
| [cli/doctor.rs](../../src/interfaces/cli/doctor.rs) | Traduz Check/State e ApkError em mensagens e status, inclusive indeterminado. O diagnóstico pode terminar em 7 após inspeção válida. | inspect, doctor, probe e fixtures APK/DEX |
| [cli/exit.rs](../../src/interfaces/cli/exit.rs) | Projeta FailureClass e eventos do supervisor para os números públicos da CLI. Constantes locais e classificação exaustiva, sem recurso vivo. | CLI, probe, supervisor e comparador |
| [cli/inspect.rs](../../src/interfaces/cli/inspect.rs) | Obtém Inventory pela API de pacote e converte as informações em texto. Custo de formatação apenas no comando de inspeção. | inspect, doctor, probe e fixtures APK/DEX |
| [cli/mod.rs](../../src/interfaces/cli/mod.rs) | Seleciona comandos e modo interno, ajuda e versão. Possui o vetor de argumentos do processo. Códigos e textos são consumidos pelo harness. | CLI, probe, supervisor e comparador |
| [lib.rs](../../src/lib.rs) | Aplica a restrição de alvo na compilação e constrói os caminhos públicos de app, execução, Android e Linux. A visibilidade no arquivo de origem pode ser mais ampla que a API atingível. | compilação da biblioteca, CLI e driver diferencial |
| [main.rs](../../src/main.rs) | Entra por cli::run e devolve ExitCode. O executável seleciona o papel de pai ou filho nos argumentos. Sem estado próprio. | CLI, probe, supervisor e comparador |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[cli/args.rs](../../src/interfaces/cli/args.rs)**

- **Tipos** `~Target` L11, `~Request` L18.
- **Campos com visibilidade declarada** `~timeout` L19, `~library` L20, `~target` L21.
- **Funções, métodos e declarações importadas** `~parse_call` L25, `~parse_probe` L54, `parse_timeout` L66.
- **Constantes** `DEFAULT_TIMEOUT` L8.
- **Imports e reexports** `std::path::PathBuf`, `std::time::Duration`, `aether::execution::abi::MAX_ARGS`.

**[cli/call.rs](../../src/interfaces/cli/call.rs)**

- **Funções, métodos e declarações importadas** `~supervise` L15, `~run_as_runner` L81.
- **Imports e reexports** `std::path::Path`, `aether::execution::abi::Invocation`, `aether::probe`, `aether::runner`, `aether::supervisor::{self, Termination}`, `super::RUNNER_MODE`, `super::args::{Request, Target}`, `super::exit`.

**[cli/doctor.rs](../../src/interfaces/cli/doctor.rs)**

- **Funções, métodos e declarações importadas** `label` L10, `~run` L18.
- **Imports e reexports** `std::path::Path`, `aether::android::package::ErrorKind`, `aether::doctor::{self, State}`, `super::exit`.

**[cli/exit.rs](../../src/interfaces/cli/exit.rs)**

- **Funções, métodos e declarações importadas** `~for_failure` L16.
- **Constantes** `~OK` L8, `~USAGE` L9, `~REJECTED` L10, `~HOST` L11, `~CHILD_FAILED` L12, `~TIMEOUT` L13, `~INDETERMINATE` L14.
- **Imports e reexports** `aether::FailureClass`.

**[cli/inspect.rs](../../src/interfaces/cli/inspect.rs)**

- **Funções, métodos e declarações importadas** `~run` L9, `render` L22.
- **Imports e reexports** `std::path::Path`, `aether::android::package::{self, Inventory, LIBRARY_ALIGNMENT}`, `super::exit`.

**[cli/mod.rs](../../src/interfaces/cli/mod.rs)**

- **Módulos** `args` L5, `call` L6, `doctor` L7, `exit` L8, `inspect` L9.
- **Funções, métodos e declarações importadas** `~run` L40, `usage_error` L74.
- **Constantes** `RUNNER_MODE` L12, `USAGE` L13.
- **Imports e reexports** `std::process::ExitCode`.

**[lib.rs](../../src/lib.rs)**

- **Módulos** `core` L9, `platform` L10, `shared` L11, `subsystems` L12.
- **Imports e reexports** `core::app::{doctor, probe, supervisor}`, `core::foundation::FailureClass`, `subsystems::android`, `subsystems::execution`, `subsystems::execution::runner`, `subsystems::linux`.

**[main.rs](../../src/main.rs)**

- **Módulos** `cli` L5.
- **Funções, métodos e declarações importadas** `main` L7.
- **Imports e reexports** `std::process::ExitCode`.

</details>

### QuickCore atual

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [core/app/doctor.rs](https://github.com/DIMAAGR/Aether/blob/577c10c/src/core/app/doctor.rs) | Coordena inspeção estática de APK, cabeçalhos ELF e página real do host. Acumula os checks nativos durante o visitante e só os devolve após sucesso do pacote inteiro. | inspect, doctor, probe e fixtures APK/DEX |
| [core/app/mod.rs](../../src/core/app/mod.rs) | Fachada dos três fluxos de aplicação. Os módulos são reexportados para o executável e os testes. | compilação da biblioteca, CLI e driver diferencial |
| [core/app/probe.rs](../../src/core/app/probe.rs) | Discrimina ELF/ZIP pelos bytes iniciais e coordena a chamada. O APK e a biblioteca extraída permanecem vivos no filho. Dupla análise do ZIP descrita nos achados. | inspect, doctor, probe e fixtures APK/DEX |
| [core/app/supervisor.rs](https://github.com/DIMAAGR/Aether/blob/577c10c/src/core/app/supervisor.rs) | Possui Child, pipes e leitores concorrentes. Limita a captura e continua drenando os pipes, observa timeout, mata e recolhe o filho. O polling fica fora da execução convidada. | CLI, probe, supervisor e comparador |
| [core/constants/mod.rs](../../src/core/constants/mod.rs) | Expõe as unidades do núcleo aos consumidores internos. Sem inicialização. | compilação da biblioteca, CLI e driver diferencial |
| [core/constants/units.rs](../../src/core/constants/units.rs) | Define unidades binárias usadas por limites de tamanho. A semântica de cada limite é do chamador. | compilação da biblioteca, CLI e driver diferencial |
| [core/foundation/failure.rs](../../src/core/foundation/failure.rs) | Enum de dois resultados para apresentação de falhas. A causa detalhada pertence aos erros específicos. | CLI, probe, supervisor e comparador |
| [core/foundation/mod.rs](../../src/core/foundation/mod.rs) | Restringe o módulo de implementação e reexporta a classe de falha. | compilação da biblioteca, CLI e driver diferencial |
| [core/mod.rs](../../src/core/mod.rs) | Declara a composição e as bases do núcleo. A direção das dependências difere entre app e foundation. | compilação da biblioteca, CLI e driver diferencial |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[core/app/doctor.rs](https://github.com/DIMAAGR/Aether/blob/577c10c/src/core/app/doctor.rs)**

- **Tipos** `+State` L10, `+Check` L17.
- **Implementações** `Check` L23.
- **Campos com visibilidade declarada** `+state` L18, `+phase` L19, `+evidence` L20.
- **Funções, métodos e declarações importadas** `new` L24, `+check` L36.
- **Imports e reexports** `std::path::Path`, `crate::platform::memory`, `crate::subsystems::android::package::{self, ApkError}`, `crate::subsystems::execution::elf::{self, ErrorKind}`.

**[core/app/mod.rs](../../src/core/app/mod.rs)**

- **Módulos** `+doctor` L3, `+probe` L4, `+supervisor` L5.

**[core/app/probe.rs](../../src/core/app/probe.rs)**

- **Tipos** `+ProbeError` L27.
- **Implementações** `ProbeError` L34, `fmt::Display for ProbeError` L43, `std::error::Error for ProbeError` L54.
- **Funções, métodos e declarações importadas** `+class` L35, `fmt` L44, `+probe` L58, `probe_apk` L71.
- **Constantes** `+PROBE_SYMBOL` L19, `+PROBE_LIBRARY` L21, `ELF_MAGIC` L23, `ZIP_MAGIC` L24.
- **Imports e reexports** `std::fmt`, `std::fs::File`, `std::io::{self, Read, Write}`, `std::path::Path`, `crate::core::foundation::FailureClass`, `crate::subsystems::android::package::{self, ApkError}`, `crate::subsystems::execution::abi::Invocation`, `crate::subsystems::execution::runner::{self, RunnerError}`.

**[core/app/supervisor.rs](https://github.com/DIMAAGR/Aether/blob/577c10c/src/core/app/supervisor.rs)**

- **Módulos** `tests` L95.
- **Tipos** `+Termination` L24, `+Outcome` L31.
- **Campos com visibilidade declarada** `+pid` L32, `+termination` L33, `+stdout` L34, `+stderr` L35.
- **Funções, métodos e declarações importadas** `+run` L39, `capture` L61, `wait` L72.
- **Testes locais** `timeout_kills_and_reaps_the_child` L99.
- **Constantes** `+OUTPUT_LIMIT` L19, `POLL_INTERVAL` L21.
- **Imports e reexports** `std::io::{self, Read}`, `std::path::Path`, `std::process::{Child, Command, Stdio}`, `std::thread`, `std::time::{Duration, Instant}`, `crate::core::constants::units::MIB`, `crate::platform::process::signal_exit`, `crate::platform::process::signal_name`, `super::*`.
- **Dependências qualificadas externas** `libc::ECHILD`, `libc::WNOHANG`, `libc::pid_t`, `libc::waitpid`.
- **Locais com unsafe** 106.

**[core/constants/mod.rs](../../src/core/constants/mod.rs)**

- **Módulos** `~units` L1.

**[core/constants/units.rs](../../src/core/constants/units.rs)**

- **Constantes** `~KIB` L3, `~MIB` L4.

**[core/foundation/failure.rs](../../src/core/foundation/failure.rs)**

- **Tipos** `+FailureClass` L6.

**[core/foundation/mod.rs](../../src/core/foundation/mod.rs)**

- **Módulos** `failure` L3.
- **Imports e reexports** `failure::FailureClass`.

**[core/mod.rs](../../src/core/mod.rs)**

- **Módulos** `~app` L3, `~constants` L4, `~foundation` L5.

</details>

### VM Darwin e publicação

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [platform/macos/memory/anonymous.rs](../../src/platforms/macos/memory/anonymous.rs) | Envolve mmap e VM Mach para dados anônimos, proteção, unmap, movimento e instalação RX a partir de origem verificada. Destino fixo requer posse do chamador. | M00, linux_memory, procura de regiões e AET-094 |
| [platform/macos/memory/copy.rs](../../src/platforms/macos/memory/copy.rs) | Lê/escreve via Mach no processo corrente. A escrita requer autorização e ausência de alias Rust vivo à região de destino. O chamador mantém a guarda durante a cópia. | M00, linux_memory, procura de regiões e AET-094 |
| [platform/macos/memory/file.rs](../../src/platforms/macos/memory/file.rs) | Mapeia dados de arquivo aberto por BorrowedFd. Verifica alinhamento/proteção e entrega endereço ao chamador que administra o intervalo. | M00, linux_memory, procura de regiões e AET-094 |
| [platform/macos/memory/jit.rs](../../src/platforms/macos/memory/jit.rs) | Publicação opt-in. Source detém origem temporária, ARMED vale na thread e ALLOWED ocupa seção Mach-O. Remapeia ao destino, confere resultado, invalida I-cache e desfaz a origem. | AET-092/093/103, variantes de publicação |
| [platform/macos/memory/mod.rs](../../src/platforms/macos/memory/mod.rs) | Reservation possui base/len, páginas carregadas e estado de unmap. Define Protection, proteções observadas e Region. Distingue VM crua/efetiva, verificação explícita, Drop e Send/Sync justificados. | M00, linux_memory, procura de regiões e AET-094 |
| [platform/macos/memory/publication_benchmark.rs](../../src/platforms/macos/memory/publication_benchmark.rs) | Benchmark opt-in sob cfg(test). Cronometra reserva/publicação/execução/liberação e concorrência com barreiras. Usa o mesmo Reservation do produto e distingue estratégias na compilação. | AET-092/093/103, variantes de publicação |
| [platform/macos/memory/regions.rs](../../src/platforms/macos/memory/regions.rs) | Consulta mach_vm_region e normaliza offsets, preservando a proteção reportada e, sob a feature, a marca do JIT. Tipos locais repr(C, packed(4)) têm verificações de tamanho. | M00, linux_memory, procura de regiões e AET-094 |
| [platform/macos/memory/residency.rs](../../src/platforms/macos/memory/residency.rs) | Conta páginas internas, externas e sujas via Mach em lotes num buffer do chamador. Exige faixa viva e protegida durante a observação. | m03, ProcFS e high-heap APEX com 0004 |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[platform/macos/memory/anonymous.rs](../../src/platforms/macos/memory/anonymous.rs)**

- **Módulos** `tests` L259.
- **Funções, métodos e declarações importadas** `native` L11, `check` L21, `~map` L38, `~hint` L48, `map_with_placement` L53, `~protect` L87, `~unmap` L100, `~move_pages` L115, `~install_rx` L146, `~remap` L182, `~is_free` L217, `mach_vm_remap` L232, `~advise_random` L249.
- **Testes locais** `fixed_map_replaces_with_zeroed_pages_and_never_executes` L263, `moved_pages_keep_content_and_protection` L286, `rejects_unaligned_ranges_before_the_kernel` L311.
- **Constantes** `VM_FLAGS_FIXED` L223, `VM_FLAGS_OVERWRITE` L224, `VM_INHERIT_COPY` L225.
- **Estáticos, TLS e símbolos de dados** `mach_task_self_` L229.
- **Imports e reexports** `super::{Protection, page_size, regions}`, `std::io`, `super::*`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::shared::testing::isolated`.
- **Dependências qualificadas externas** `libc::MADV_RANDOM`, `libc::MAP_ANON`, `libc::MAP_FAILED`, `libc::MAP_FIXED`, `libc::MAP_PRIVATE`, `libc::PROT_EXEC`, `libc::PROT_READ`, `libc::PROT_WRITE`, `libc::c_int`, `libc::c_uint`, `libc::c_void`, `libc::mach_port_t`, `libc::madvise`, `libc::mmap`, `libc::mprotect`, `libc::munmap`.
- **Locais com unsafe** 38, 44, 50, 53, 63, 87, 90, 100, 103, 115, 127, 134, 146, 160, 182, 192, 227, 249, 251, 270, 293, 314.
- **ABI C explícita** 227.

**[platform/macos/memory/copy.rs](../../src/platforms/macos/memory/copy.rs)**

- **Funções, métodos e declarações importadas** `mach_vm_read_overwrite` L4, `mach_vm_write` L5, `~read` L8, `~write` L25.
- **Estáticos, TLS e símbolos de dados** `mach_task_self_` L3.
- **Dependências qualificadas externas** `libc::mach_port_t`.
- **Locais com unsafe** 2, 11, 25, 30.
- **ABI C explícita** 2.

**[platform/macos/memory/file.rs](../../src/platforms/macos/memory/file.rs)**

- **Funções, métodos e declarações importadas** `~map` L8.
- **Imports e reexports** `super::{Protection, page_size}`, `std::io`, `std::os::fd::{AsRawFd, BorrowedFd}`.
- **Dependências qualificadas externas** `libc::MAP_FAILED`, `libc::MAP_FIXED`, `libc::MAP_PRIVATE`, `libc::MAP_SHARED`, `libc::mmap`.
- **Locais com unsafe** 8, 37.

**[platform/macos/memory/jit.rs](../../src/platforms/macos/memory/jit.rs)**

- **Módulos** `tests` L189.
- **Tipos** `Source` L69, `Write` L116, `Callback` L129.
- **Implementações** `Source` L74, `Drop for Source` L105.
- **Funções, métodos e declarações importadas** `~publish` L37, `map` L75, `drop` L106, `write` L141, `copy_into_jit` L165, `pthread_jit_write_with_callback_np` L182, `run` L196, `signal_from_child` L204.
- **Testes locais** `published_code_runs_and_reads_as_effective_rx` L230, `published_code_is_not_writable_outside_the_window` L290, `install_rx_copies_published_code_to_the_guest_address` L317, `rwx_without_the_publication_tag_still_violates_wx` L342, `the_callback_only_writes_the_armed_request` L374, `allowlist_holds_the_callback` L392.
- **Constantes** `~TAG` L27, `RWX` L29, `RETURN_42` L194.
- **Estáticos, TLS e símbolos de dados** `ARMED` L126, `ALLOWED` L137.
- **Imports e reexports** `std::cell::Cell`, `std::io`, `std::ptr`, `super::{anonymous, page_size, regions}`, `super::super::{Protection, Reservation}`, `super::*`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::shared::testing::isolated`.
- **Dependências qualificadas externas** `libc::EACCES`, `libc::EPERM`, `libc::MAP_ANON`, `libc::MAP_FAILED`, `libc::MAP_JIT`, `libc::MAP_PRIVATE`, `libc::PROT_EXEC`, `libc::PROT_READ`, `libc::PROT_WRITE`, `libc::SIGBUS`, `libc::SIGSEGV`, `libc::SIG_DFL`, `libc::WIFSIGNALED`, `libc::WTERMSIG`, `libc::_exit`, `libc::c_int`, `libc::c_uint`, `libc::c_void`, `libc::fork`, `libc::mmap`, `libc::mprotect`, `libc::signal`, `libc::waitpid`.
- **Locais com unsafe** 37, 50, 64, 78, 109, 136, 153, 173, 180, 199, 207, 211, 217, 221, 302, 305, 329, 349, 368.
- **ABI C explícita** 129, 165, 180, 199.
- **Assembly, dados incluídos ou macros de estado/geração** 122.

**[platform/macos/memory/mod.rs](../../src/platforms/macos/memory/mod.rs)**

- **Módulos** `~anonymous` L17, `~copy` L18, `~file` L19, `jit` L21, `regions` L22, `~residency` L23, `publication_benchmark` L420, `tests` L423, `isolated` L711.
- **Tipos** `+Protection` L27, `+ObservedProtection` L47, `+Region` L78, `+Reservation` L160, `MallocStatistics` L765.
- **Implementações** `Protection` L34, `ObservedProtection` L53, `std::fmt::Display for ObservedProtection` L61, `Region` L89, `std::fmt::Display for Region` L108, `Send for Reservation` L171, `Sync for Reservation` L173, `Reservation` L175, `Drop for Reservation` L398.
- **Campos com visibilidade declarada** `+read` L48, `+write` L49, `+execute` L50, `+range` L79, `+protection` L82, `+jit` L86.
- **Funções, métodos e declarações importadas** `to_native` L35, `~violates_wx` L56, `fmt` L62, `+effective_protection` L96, `fmt` L112, `~protections` L124, `+page_size` L129, `+protection_at` L139, `+new` L176, `~with_hint` L180, `+base` L212, `+len` L216, `+load` L226, `+write` L294, `+make_read_only` L317, `protect` L341, `+regions` L358, `+release` L367, `unmap` L381, `drop` L399, `invalid` L410, `sys_icache_invalidate` L416, `~range_is_unmapped` L715, `~allocate_at` L726, `~deallocate` L744, `~heap_blocks_in_use` L754, `malloc_zone_statistics` L781, `mach_vm_allocate` L783, `mach_vm_deallocate` L789.
- **Testes locais** `protection_at_reports_the_current_stack_page` L427, `load_applies_final_protection_without_wx` L446, `drop_releases_the_range_after_a_failed_load` L479, `write_only_reaches_loaded_read_write_pages` L513, `make_read_only_only_reduces_read_write_pages` L534, `drop_releases_the_range_after_a_failed_relocation` L581, `repeated_load_and_release_free_mappings_and_metadata` L607, `failed_unmap_keeps_ownership_until_drop` L654, `the_range_is_unmapped_at_most_once` L676, `load_rejects_overlap_and_misaligned_ranges` L798.
- **Constantes** `CYCLES` L632, `KERN_SUCCESS` L773, `KERN_NO_SPACE` L774, `VM_FLAGS_FIXED` L775.
- **Estáticos, TLS e símbolos de dados** `mach_task_self_` L779.
- **Imports e reexports** `std::io`, `std::ops::Range`, `std::ptr::NonNull`, `super::*`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::shared::testing::isolated`.
- **Dependências qualificadas externas** `libc::MAP_ANON`, `libc::MAP_FAILED`, `libc::MAP_PRIVATE`, `libc::PROT_EXEC`, `libc::PROT_NONE`, `libc::PROT_READ`, `libc::PROT_WRITE`, `libc::_SC_PAGESIZE`, `libc::c_int`, `libc::c_uint`, `libc::c_void`, `libc::mach_port_t`, `libc::mmap`, `libc::mprotect`, `libc::munmap`, `libc::size_t`, `libc::sysconf`.
- **Locais com unsafe** 131, 171, 173, 190, 258, 273, 284, 308, 344, 389, 414, 732, 747, 759, 777.
- **ABI C explícita** 414, 777.

**[platform/macos/memory/publication_benchmark.rs](../../src/platforms/macos/memory/publication_benchmark.rs)**

- **Tipos** `Sample` L48.
- **Funções, métodos e declarações importadas** `cpu_time` L22, `code_image` L33, `call` L41, `emit` L59, `benchmark` L74.
- **Testes locais** `aet_103_publication_benchmark` L233.
- **Constantes** `ROUNDS` L4, `SIZES` L5, `STEADY_CALLS` L14, `THREAD_CALLS` L15, `STRATEGY` L18, `STRATEGY` L20.
- **Imports e reexports** `super::{Protection, Reservation, page_size}`, `std::{hint::black_box, sync::Barrier, time::Instant}`.
- **Dependências qualificadas externas** `libc::RUSAGE_SELF`, `libc::getrusage`, `libc::rusage`, `libc::timeval`.
- **Locais com unsafe** 25, 28, 44.
- **ABI C explícita** 44.

**[platform/macos/memory/regions.rs](../../src/platforms/macos/memory/regions.rs)**

- **Tipos** `VmRegionBasicInfo64` L113, `VmRegionExtendedInfo` L136.
- **Funções, métodos e declarações importadas** `~query` L7, `published_jit` L72, `published_jit` L99, `mach_vm_region` L157.
- **Constantes** `VM_REGION_BASIC_INFO_64` L105, `KERN_INVALID_ADDRESS` L107, `VM_REGION_BASIC_INFO_COUNT_64` L108, `VM_REGION_EXTENDED_INFO` L127, `VM_REGION_EXTENDED_INFO_COUNT` L129.
- **Estáticos, TLS e símbolos de dados** `mach_task_self_` L155.
- **Imports e reexports** `std::io`, `super::{ObservedProtection, Region}`.
- **Dependências qualificadas externas** `libc::PROT_EXEC`, `libc::PROT_READ`, `libc::PROT_WRITE`, `libc::c_int`, `libc::c_uchar`, `libc::c_uint`, `libc::c_ushort`, `libc::mach_port_t`.
- **Locais com unsafe** 23, 80, 153.
- **ABI C explícita** 153.

**[platform/macos/memory/residency.rs](../../src/platforms/macos/memory/residency.rs)**

- **Tipos** `~ResidentPages` L6.
- **Implementações** `ResidentPages` L12.
- **Campos com visibilidade declarada** `+internal` L7, `+external` L8, `+internal_dirty` L9.
- **Funções, métodos e declarações importadas** `~count` L15, `mach_vm_page_range_query` L68.
- **Constantes** `PRESENT` L20, `FICTITIOUS` L21, `DIRTY` L22, `SPECULATIVE` L23, `EXTERNAL` L24.
- **Estáticos, TLS e símbolos de dados** `mach_task_self_` L67.
- **Imports e reexports** `std::{io, ops::Range}`.
- **Dependências qualificadas externas** `libc::c_int`, `libc::mach_port_t`.
- **Locais com unsafe** 15, 35, 66.
- **ABI C explícita** 66.

</details>

### Fachadas e primitivas do host

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [platform/macos/mod.rs](../../src/platforms/macos/mod.rs) | Agrupa capacidades Darwin por operação. Não possui estado nem despacha dinamicamente. | compilação da biblioteca, CLI e driver diferencial |
| [platform/macos/process.rs](../../src/platforms/macos/process.rs) | Fornece sinais de término, PID, chave de pthread, saída imediata, streams herdadas, argumentos, entropia, relógios e scheduling. O chamador controla a validade da thread alvo ou do arquivo. | linux_memory, linux_threads e bootstrap Bionic |
| [platform/macos/signals.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/platforms/macos/signals.rs) | Envolve sigaltstack, sigaction, máscara, espera e entrega padrão do host. AltStack guarda o estado anterior e sua restauração tem afinidade com a thread. | signal_context, SCS e bootstrap com x18 auditado |
| [platform/mod.rs](../../src/platforms/mod.rs) | Seleciona o backend na compilação e reexporta quatro capacidades concretas com alcance de crate. | compilação da biblioteca, CLI e driver diferencial |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[platform/macos/mod.rs](../../src/platforms/macos/mod.rs)**

- **Módulos** `+memory` L3, `~process` L4, `~signals` L5, `~thread_pointer` L6.

**[platform/macos/process.rs](../../src/platforms/macos/process.rs)**

- **Tipos** `~Stream` L71, `~Clock` L137, `~Scheduling` L184.
- **Campos com visibilidade declarada** `+number` L72, `+file` L73, `+readable` L74, `+writable` L75, `+nonblocking` L76, `+append` L77.
- **Funções, métodos e declarações importadas** `~signal_exit` L6, `+signal_name` L11, `~pid` L26, `~process_nice` L31, `~thread_key` L44, `~signal_thread` L51, `~is_initial_thread` L61, `~exit_worker` L66, `~inherited_streams` L80, `~arguments` L116, `~entropy` L128, `~clock_time` L145, `~scheduling` L164.
- **Imports e reexports** `std::os::unix::process::ExitStatusExt`, `std::process::ExitStatus`, `std::os::fd::FromRawFd`.
- **Dependências qualificadas externas** `libc::CLOCK_MONOTONIC`, `libc::CLOCK_MONOTONIC_RAW`, `libc::CLOCK_PROCESS_CPUTIME_ID`, `libc::CLOCK_REALTIME`, `libc::CLOCK_THREAD_CPUTIME_ID`, `libc::EBADF`, `libc::F_DUPFD_CLOEXEC`, `libc::F_GETFL`, `libc::O_ACCMODE`, `libc::O_APPEND`, `libc::O_NONBLOCK`, `libc::O_RDONLY`, `libc::O_WRONLY`, `libc::PRIO_PROCESS`, `libc::SCHED_FIFO`, `libc::SCHED_OTHER`, `libc::SCHED_RR`, `libc::SIGABRT`, `libc::SIGBUS`, `libc::SIGFPE`, `libc::SIGILL`, `libc::SIGKILL`, `libc::SIGSEGV`, `libc::SIGSYS`, `libc::SIGTERM`, `libc::SIGTRAP`, `libc::_NSGetArgc`, `libc::_NSGetArgv`, `libc::_NSGetEnviron`, `libc::__error`, `libc::_exit`, `libc::c_char`, `libc::clock_gettime`, `libc::fcntl`, `libc::getentropy`, `libc::getpid`, `libc::getpriority`, `libc::pthread_getschedparam`, `libc::pthread_kill`, `libc::pthread_main_np`, `libc::pthread_self`, `libc::pthread_t`, `libc::sched_param`, `libc::timespec`.
- **Locais com unsafe** 28, 33, 46, 51, 53, 63, 68, 86, 95, 100, 119, 130, 155, 159, 168.

**[platform/macos/signals.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/platforms/macos/signals.rs)**

- **Tipos** `~AltStack` L4, `~Handler` L61.
- **Implementações** `AltStack` L6.
- **Funções, métodos e declarações importadas** `~current` L7, `~install` L21, `~restore` L46, `~on_stack` L56, `~action` L64, `~set_mask` L85, `~default_delivery` L95, `~wait` L104.
- **Imports e reexports** `std::{io, mem::MaybeUninit, ops::Range}`.
- **Dependências qualificadas externas** `libc::SA_ONSTACK`, `libc::SA_RESTART`, `libc::SA_SIGINFO`, `libc::SIG_DFL`, `libc::SIG_SETMASK`, `libc::SS_DISABLE`, `libc::SS_ONSTACK`, `libc::c_void`, `libc::pthread_sigmask`, `libc::raise`, `libc::sigaction`, `libc::sigaltstack`, `libc::siginfo_t`, `libc::signal`, `libc::sigset_t`, `libc::sigwait`, `libc::stack_t`.
- **Locais com unsafe** 10, 15, 21, 35, 46, 48, 79, 87, 98, 107.
- **ABI C explícita** 61.

**[platform/mod.rs](../../src/platforms/mod.rs)**

- **Módulos** `macos` L3.
- **Imports e reexports** `macos::{memory, process, signals, thread_pointer}`.

</details>

### TLS, x18 e pontes ARM64

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [platform/macos/thread_pointer/art-images.tsv](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/platforms/macos/thread_pointer/art-images.tsv) | Dados fixados por identidade de artefato, intervalo RX e RELRO. Consumidos pelo backend via include_str e pelo auditor de APEX via caminho físico. O arquivo é parte da reprodução. | m03, ProcFS e high-heap APEX com 0004 |
| [platform/macos/thread_pointer/cell.S](../../src/platforms/macos/thread_pointer/cell.S) | Define célula TLV Mach-O, descritor e acessores pela ABI do dyld. A célula vive por thread. A medição separa primeiro acesso e caminho quente. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/check.S](../../src/platforms/macos/thread_pointer/check.S) | Fixture de registradores vivos e snapshots antes/depois dos acessos. Incluída pelo módulo de testes; fornece símbolos de início e fim. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/encoding.rs](../../src/platforms/macos/thread_pointer/encoding.rs) | Codifica operandos A64 e verifica alcance/alinhamento. Code fornece buffer de palavras e iteração de bytes. Custo na preparação e impacto indireto nas instruções geradas. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/library.rs](../../src/platforms/macos/thread_pointer/library.rs) | Une catálogo por hash, offsets RX/RELRO, adaptação TLS/SVC/x18 e instalação próxima dos stubs. O chamador deve manter a reserva auxiliar; o custo de leitura, cópia e hash ocorre na publicação. | process_entry, bionic_resources, bootstrap e threads Bionic |
| [platform/macos/thread_pointer/mod.rs](../../src/platforms/macos/thread_pointer/mod.rs) | Resolve identidade, seleciona plano, prepara stubs, mede janelas e acopla célula por thread com Restore. Emite também os destinos Linux antes da publicação. Separar política de perfil do mecanismo merece prova de link. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/probe.S](../../src/platforms/macos/thread_pointer/probe.S) | Fixtures de acesso com estado de registradores conhecido e caminhos concorrentes; suas janelas são copiadas para a reserva de teste. Montado só pelo módulo de testes. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/slot.S](../../src/platforms/macos/thread_pointer/slot.S) | Macro de ponte e entrada/retorno de thread. Salva estado do convidado, chama cinco símbolos Linux distintos e restaura o frame apropriado. Dependências binárias e frequências estão descritas acima. | process_entry, bionic_resources, bootstrap e threads Bionic |
| [platform/macos/thread_pointer/strategy.rs](../../src/platforms/macos/thread_pointer/strategy.rs) | Resolve Strategy em Plan uma vez, prepara pool e emite o Site adequado. A constante associada PRODUCTION escolhe TLV. O stub de produção não relê a estratégia a cada acesso. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/tests.rs](../../src/platforms/macos/thread_pointer/tests.rs) | Carrega as janelas Assembly próprias e confere GPR, SIMD, flags, isolamento entre threads e rejeições de identidade/alcance. Depende dos nomes de símbolos e da execução isolada. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/variants.S](../../src/platforms/macos/thread_pointer/variants.S) | Rotinas da ponte pthread e medições isoladas de frame, acessor e thunk. Entra na imagem por variants.rs, sob feature experimental. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/variants.rs](../../src/platforms/macos/thread_pointer/variants.rs) | Experimentos A/B/C e medições de componentes dependentes de tls-variants. Estado de pthread e pressupostos da ABI privada são exclusivos das variantes identificadas. | thread_pointer/tests, tls_window e AET-090 |
| [platform/macos/thread_pointer/x18.rs](../../src/platforms/macos/thread_pointer/x18.rs) | Célula lógica por thread e tabela de sítios auditados para acesso a x18. Compara posição e palavra esperada antes de reescrever a cópia. A recusa de SCS fora do perfil é parte do oráculo. | signal_context, SCS e bootstrap com x18 auditado |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[platform/macos/thread_pointer/art-images.tsv](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/platforms/macos/thread_pointer/art-images.tsv)**

Linhas 2–59 contêm as entradas de dados da tabela por SHA-256. Sem funções, estado mutável ou FFI próprios.

**[platform/macos/thread_pointer/cell.S](../../src/platforms/macos/thread_pointer/cell.S)**

- **Rótulos, macros e entradas nomeadas** `_aether_guest_tp` L7, `_aether_current_tls_cell` L18, `_aether_guest_tp_descriptor` L31.

**[platform/macos/thread_pointer/check.S](../../src/platforms/macos/thread_pointer/check.S)**

- **Rótulos, macros e entradas nomeadas** `_aether_tls_check` L4, `_aether_tls_check_end` L23, `tls_snapshot` L27, `_aether_tls_snapshot` L84, `_aether_tls_snapshot_end` L160.

**[platform/macos/thread_pointer/encoding.rs](../../src/platforms/macos/thread_pointer/encoding.rs)**

- **Módulos** `tests` L158.
- **Tipos** `~Code` L9, `Target` L37.
- **Implementações** `Code` L14, `Deref for Code` L36, `DerefMut for Code` L43.
- **Funções, métodos e declarações importadas** `~new` L15, `~push` L22, `~extend` L27, `~bytes` L31, `deref` L38, `deref_mut` L44, `~branch` L55, `~ldr_literal` L64, `pair` L72, `~stp_pre` L78, `~stp` L83, `~ldp` L88, `~ldp_post` L93, `unsigned` L97, `~ldr` L105, `~str` L110, `~push` L116, `~pop` L122, `~blr` L126, `~mrs_nzcv` L130, `~msr_nzcv` L134, `~movz` L140, `~cbz` L146, `~mov` L153.
- **Testes locais** `matches_the_assembler` L163, `rejects_unencodable_operands` L190.
- **Constantes** `~NOP` L49, `~SP` L51, `~ZR` L52, `~LR` L53.
- **Imports e reexports** `std::{io, ops::{Deref, DerefMut}}`, `super::*`.

**[platform/macos/thread_pointer/library.rs](../../src/platforms/macos/thread_pointer/library.rs)**

- **Funções, métodos e declarações importadas** `art_image` L6, `~art_relro` L18, `executable_segment` L25, `~publish_fixed_code` L47, `x18_sites` L121.
- **Imports e reexports** `super::{MRS, MSR, Plan, Strategy, add_svc, encode, sha256_hex}`, `crate::platform::memory::{Protection, Reservation, anonymous, page_size}`, `std::{fs::File, io, os::unix::fs::FileExt}`.
- **Locais com unsafe** 47, 117.
- **Assembly, dados incluídos ou macros de estado/geração** 7.

**[platform/macos/thread_pointer/mod.rs](../../src/platforms/macos/thread_pointer/mod.rs)**

- **Módulos** `encoding` L11, `strategy` L12, `variants` L14, `tests` L374, `library` L376, `x18` L377.
- **Tipos** `~Adapted` L42, `Window` L188, `Restore` L273.
- **Implementações** `Window` L192, `Drop for Restore` L274.
- **Campos com visibilidade declarada** `+file` L43, `+stubs` L44, `+sites` L45.
- **Funções, métodos e declarações importadas** `aether_tls_slot_bridge` L26, `aether_current_tls_cell` L28, `aether_linux_svc_bridge` L29, `aether_linux_clone_bridge` L30, `aether_linux_teardown_bridge` L31, `aether_linux_enter_thread` L32, `cell` L36, `stub` L58, `~prepare` L90, `~prepare_with` L94, `adapt` L99, `~prepare_dalvikvm` L109, `encode` L119, `publish` L193, `entry` L222, `~measure_window` L228, `~measure_window_with` L232, `~measure_window_threads` L245, `~current_cell` L269, `drop` L275, `~enter_guest_thread` L283, `~in_session` L296, `~add_linux_gates` L307, `add_svc` L322.
- **Constantes** `LINKER` L48, `LINKER_SITES` L49, `~DALVIKVM` L50, `HOT` L52, `WINDOW` L53.
- **Imports e reexports** `crate::shared::algorithms::digest::sha256_hex`, `std::{io, ops::Range}`, `strategy::Strategy`, `variants::{Component, measure_component}`, `encoding::{NOP, branch}`, `strategy::{MRS, MSR, Plan, Site}`, `super::memory::{Protection, Reservation, page_size}`, `library::{art_relro, publish_fixed_code}`, `x18::{read as read_x18, reset as reset_x18, write as write_x18}`.
- **Locais com unsafe** 25, 39, 277, 283, 286, 289, 299.
- **ABI C explícita** 25.
- **Assembly, dados incluídos ou macros de estado/geração** 23, 24.

**[platform/macos/thread_pointer/probe.S](../../src/platforms/macos/thread_pointer/probe.S)**

- **Rótulos, macros e entradas nomeadas** `tls_snap` L7, `tls_case` L54, `_aether_probe_` L55, `_aether_probe_spin` L200, `_aether_probe_spin_end` L211.

**[platform/macos/thread_pointer/slot.S](../../src/platforms/macos/thread_pointer/slot.S)**

- **Rótulos, macros e entradas nomeadas** `aether_bridge` L5, `_aether_tls_slot_bridge` L107, `_aether_linux_svc_bridge` L108, `_aether_x18_bridge` L109, `_aether_linux_clone_bridge` L110, `_aether_linux_teardown_bridge` L111, `_aether_linux_enter_thread` L113.
- **Chamadas ou desvios simbólicos** `_aether_linux_svc` L45, `_aether_linux_exit_thread_frame` L50, `_aether_linux_leave_thread` L51, `_aether_linux_clone` L60, `_aether_linux_teardown_frame` L64, `_aether_linux_leave_thread` L65, `_aether_x18_cell` L67, `_aether_current_tls_cell` L70, `_aether_linux_set_thread_frame` L133.

**[platform/macos/thread_pointer/strategy.rs](../../src/platforms/macos/thread_pointer/strategy.rs)**

- **Módulos** `tests` L204.
- **Tipos** `+Strategy` L19, `~Plan` L72, `~Site` L83.
- **Implementações** `Strategy` L37, `Plan` L92.
- **Funções, métodos e declarações importadas** `aether_guest_tp_descriptor` L14, `+name` L53, `+from_name` L66, `~resolve` L93, `~pool` L117, `~site` L130, `~slot` L143, `tlv_stub` L155.
- **Testes locais** `common_read_uses_the_destination_and_a_32_byte_frame` L208, `special_registers_use_the_saved_slot` L218, `production_code_never_reads_tpidrro` L230.
- **Constantes** `~MRS` L10, `~MSR` L11, `+PRODUCTION` L39, `+ALL` L42.
- **Imports e reexports** `super::encoding::{Code, LR, SP, ZR, blr, branch, ldp, ldp_post, ldr, ldr_literal, mrs_nzcv, msr_nzcv, stp, stp_pre, str}`, `std::io`, `super::*`.
- **Locais com unsafe** 13, 99, 102.
- **ABI C explícita** 13.

**[platform/macos/thread_pointer/tests.rs](../../src/platforms/macos/thread_pointer/tests.rs)**

- **Módulos** `ends` L136.
- **Funções, métodos e declarações importadas** `aether_tls_check` L7, `aether_tls_snapshot` L9, `aether_probe_spin` L11, `function` L16, `publish` L26, `set_cell` L48, `get_cell` L53, `probes` L135.
- **Testes locais** `preserves_live_registers_and_resets_nested_session` L59, `preserves_full_simd_status_and_general_registers_for_xzr` L94, `every_destination_and_source_keeps_the_abi` L178, `concurrent_threads_read_only_their_own_cell` L222, `refuses_unknown_images_and_unreachable_stubs` L267, `production_strategy_rewrites_mrs_xzr_without_a_stub` L274, `stub_area_ends_aligned_for_appended_literals` L284.
- **Constantes** `TP` L183.
- **Estáticos, TLS e símbolos de dados** `aether_tls_check_end` L8, `aether_tls_snapshot_end` L10, `aether_probe_spin_end` L12.
- **Imports e reexports** `super::*`, `crate::platform::memory::{Protection, Reservation, page_size}`, `crate::shared::testing::isolated`.
- **Locais com unsafe** 6, 20, 50, 55, 77, 78, 111, 112, 130, 137, 193, 194, 243, 246, 250.
- **ABI C explícita** 6, 78, 112, 130, 137, 194, 246.
- **Assembly, dados incluídos ou macros de estado/geração** 4, 5, 128.

**[platform/macos/thread_pointer/variants.S](../../src/platforms/macos/thread_pointer/variants.S)**

- **Rótulos, macros e entradas nomeadas** `frame_save` L3, `frame_restore` L37, `_aether_tls_pthread_bridge` L74, `_aether_bench_frame` L91, `_aether_bench_accessor` L103, `_aether_bench_thunk` L117.
- **Chamadas ou desvios simbólicos** `_pthread_getspecific` L81, `_aether_current_tls_cell` L84.

**[platform/macos/thread_pointer/variants.rs](../../src/platforms/macos/thread_pointer/variants.rs)**

- **Módulos** `tests` L278.
- **Tipos** `~Plan` L68, `+Component` L251.
- **Implementações** `Plan` L74.
- **Funções, métodos e declarações importadas** `aether_tls_pthread_bridge` L19, `aether_bench_frame` L20, `aether_bench_accessor` L21, `aether_bench_thunk` L22, `aether_guest_tp_descriptor` L23, `key` L34, `~couple` L50, `~resolve` L75, `~pool` L119, `~site` L131, `pthread_slot` L151, `pthread_stub` L162, `tsd_stub` L197, `+measure_component` L261.
- **Testes locais** `variant_c_uses_only_the_destination` L282, `verified_pthread_body_matches_this_host` L291.
- **Constantes** `GETSPECIFIC` L60, `MRS_TPIDRRO` L65, `AND_ALIGN8` L66.
- **Estáticos, TLS e símbolos de dados** `AETHER_TLS_KEY` L28, `KEY` L32.
- **Imports e reexports** `super::encoding::{Code, LR, SP, ZR, blr, branch, cbz, ldp_post, ldr, ldr_literal, mov, movz, pop, push, stp_pre, str}`, `super::strategy::{MRS, Site, Strategy}`, `std::{io, sync::{OnceLock, atomic::{AtomicU64, Ordering}}, time::{Duration, Instant}}`, `super::*`.
- **Dependências qualificadas externas** `libc::pthread_getspecific`, `libc::pthread_key_create`, `libc::pthread_key_t`, `libc::pthread_setspecific`.
- **Locais com unsafe** 18, 27, 39, 53, 83, 94, 97, 106, 108, 266.
- **ABI C explícita** 18.
- **Assembly, dados incluídos ou macros de estado/geração** 17, 106.

**[platform/macos/thread_pointer/x18.rs](../../src/platforms/macos/thread_pointer/x18.rs)**

- **Módulos** `tests` L89.
- **Funções, métodos e declarações importadas** `aether_x18_bridge` L8, `aether_x18_cell` L12, `~reset` L16, `~read` L20, `~write` L24, `~patch` L38.
- **Testes locais** `audited_store_and_reload_use_the_calling_threads_logical_x18` L95.
- **Constantes** `~LINKER_X18` L28, `~LIBC_X18` L29.
- **Estáticos, TLS e símbolos de dados** `VALUE` L5.
- **Imports e reexports** `super::{Adapted, NOP, branch}`, `std::{cell::Cell, io}`, `super::*`, `crate::platform::memory::{Protection, Reservation, page_size}`, `std::sync::Barrier`.
- **Locais com unsafe** 7, 11, 144, 145, 147.
- **ABI C explícita** 7, 12, 144.
- **Assembly, dados incluídos ou macros de estado/geração** 5.

</details>

### Shared e testes locais

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [shared/algorithms/checksum.rs](../../src/shared/algorithms/checksum.rs) | CRC-32 por tabela calculada em compilação e Adler-32 em blocos limitados para evitar overflow. Polinômio, módulo e largura de bloco pertencem ao algoritmo. | inspect, doctor, probe e fixtures APK/DEX |
| [shared/algorithms/digest.rs](../../src/shared/algorithms/digest.rs) | Formata SHA-256 dos bytes em hexadecimal usando sha2. Serve ao APK, ao loader e às janelas auditadas; custo de carga, fora do hot path por instrução. | segments, relocations, imports, lifecycle, probe |
| [shared/algorithms/mod.rs](../../src/shared/algorithms/mod.rs) | Agrupa checksum e digest. Seus consumidores definem a política de integridade. | compilação da biblioteca, CLI e driver diferencial |
| [shared/codecs/binary/little_endian.rs](../../src/shared/codecs/binary/little_endian.rs) | Converte slices verificadas pelo chamador em u16/u32/u64. O índice é pré-condição; um codec genérico não deve suprimir o erro de formato do chamador. | segments, relocations, imports, lifecycle, probe |
| [shared/codecs/binary/mod.rs](../../src/shared/codecs/binary/mod.rs) | Fachada do leitor little-endian. | compilação da biblioteca, CLI e driver diferencial |
| [shared/codecs/mod.rs](../../src/shared/codecs/mod.rs) | Declara codecs binário e ZIP. A validação de formato continua com cada leitor. | compilação da biblioteca, CLI e driver diferencial |
| [shared/codecs/zip/mod.rs](../../src/shared/codecs/zip/mod.rs) | Possui diretório de entradas e empresta bytes do arquivo. Valida nomes, offsets, sobreposição, limites, inflate e CRC. Cow permite empréstimo no caminho armazenado. Fixture builder é cfg(test). | inspect, doctor, probe e fixtures APK/DEX |
| [shared/mod.rs](../../src/shared/mod.rs) | Fachada de algoritmos, codecs e apoio de testes condicionado a cfg(test). Sem referência a subsistemas. | compilação da biblioteca, CLI e driver diferencial |
| [shared/testing.rs](../../src/shared/testing.rs) | Lança o próprio binário libtest com seleção exata, variável por teste e conferência de uma execução no filho. O auxiliar de integração tem fronteira de crate e convenção de nome diferentes. | AET-094 em ambas as variantes |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[shared/algorithms/checksum.rs](../../src/shared/algorithms/checksum.rs)**

- **Módulos** `tests` L46.
- **Funções, métodos e declarações importadas** `~crc32` L4, `~adler32` L30.
- **Testes locais** `crc32_matches_check_value` L50, `adler32_matches_reference_values` L56.
- **Constantes** `TABLE` L5, `MOD` L31.
- **Imports e reexports** `super::*`.

**[shared/algorithms/digest.rs](../../src/shared/algorithms/digest.rs)**

- **Funções, métodos e declarações importadas** `~sha256_hex` L6.
- **Imports e reexports** `sha2::{Digest, Sha256}`.

**[shared/algorithms/mod.rs](../../src/shared/algorithms/mod.rs)**

- **Módulos** `~checksum` L1, `~digest` L2.

**[shared/codecs/binary/little_endian.rs](../../src/shared/codecs/binary/little_endian.rs)**

- **Funções, métodos e declarações importadas** `~u16_at` L4, `~u32_at` L8, `~u64_at` L12.

**[shared/codecs/binary/mod.rs](../../src/shared/codecs/binary/mod.rs)**

- **Módulos** `~little_endian` L1.

**[shared/codecs/mod.rs](../../src/shared/codecs/mod.rs)**

- **Módulos** `~binary` L1, `~zip` L2.

**[shared/codecs/zip/mod.rs](../../src/shared/codecs/zip/mod.rs)**

- **Módulos** `~tests` L421.
- **Tipos** `~ZipErrorKind` L36, `~ZipError` L54, `~Method` L87, `~Entry` L94, `~ZipArchive` L108.
- **Implementações** `ZipError` L59, `fmt::Display for ZipError` L68, `<'a> ZipArchive<'a>` L113.
- **Campos com visibilidade declarada** `~kind` L55, `~message` L56, `~name` L95, `~method` L96, `~compressed_size` L97, `~size` L98, `~crc32` L99, `~header_offset` L101, `~data_offset` L103.
- **Funções, métodos e declarações importadas** `new` L60, `fmt` L69, `truncated` L74, `malformed` L78, `unsupported` L82, `~parse` L114, `~entries` L162, `~find` L166, `~read` L172, `find_eocd` L231, `parse_central` L250, `validate_name` L367, `check_overlaps` L397, `~build` L425, `kind` L475.
- **Testes locais** `reads_stored_and_deflated_entries` L480, `rejects_truncation_anywhere` L496, `rejects_duplicate_names` L504, `rejects_unsafe_paths` L510, `rejects_overlapping_entries` L528, `enforces_extraction_limit_and_crc` L539, `stops_inflating_past_the_declared_size` L564, `rejects_unsupported_features` L580.
- **Constantes** `~MAX_ENTRIES` L20, `~MAX_NAME_LEN` L22, `EOCD_SIGNATURE` L24, `CENTRAL_SIGNATURE` L25, `LOCAL_SIGNATURE` L26, `EOCD_SIZE` L27, `CENTRAL_SIZE` L28, `LOCAL_SIZE` L29, `MAX_COMMENT` L30, `FLAG_ENCRYPTED` L32, `FLAG_STRONG_ENCRYPTION` L33.
- **Imports e reexports** `std::borrow::Cow`, `std::collections::HashSet`, `std::fmt`, `crate::shared::algorithms::checksum::crc32`, `crate::shared::codecs::binary::little_endian::{u16_at, u32_at}`, `super::*`.
- **Dependências qualificadas externas** `miniz_oxide::deflate`, `miniz_oxide::inflate`.

**[shared/mod.rs](../../src/shared/mod.rs)**

- **Módulos** `~algorithms` L3, `~codecs` L4, `~testing` L6.

**[shared/testing.rs](../../src/shared/testing.rs)**

- **Funções, métodos e declarações importadas** `~isolated` L11.
- **Constantes** `CHILD` L4.
- **Imports e reexports** `std::process::Command`.

</details>

### Pacote Android

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [subsystems/android/mod.rs](../../src/subsystems/android/mod.rs) | Expõe o contrato de pacote Android utilizado por CLI e app. | inspect, doctor, probe e fixtures APK/DEX |
| [subsystems/android/package/axml.rs](../../src/subsystems/android/package/axml.rs) | Decodifica chunks, pool de strings, atributos e eventos do XML binário. Estados e coleções temporários ficam na análise. Distinguir decodificação de política de manifesto. | inspect, doctor, probe e fixtures APK/DEX |
| [subsystems/android/package/dex.rs](../../src/subsystems/android/package/dex.rs) | Valida cabeçalho, tamanho e Adler-32 e reconhece entradas DEX. Trabalha sobre slice e produz metadados. O runtime ART executa os métodos em outra etapa. | inspect, doctor, probe e fixtures APK/DEX |
| [subsystems/android/package/manifest.rs](../../src/subsystems/android/package/manifest.rs) | Interpreta eventos, IDs Android e namespace para obter pacote, SDKs e Activity inicial. Conserva estado das activities e dos filtros durante o parse. | inspect, doctor, probe e fixtures APK/DEX |
| [subsystems/android/package/mod.rs](../../src/subsystems/android/package/mod.rs) | Possui inventário, budgets e erros de pacote. Converte erro ZIP, valida manifesto/DEX, enumera ABIs, entrega slices ao visitante e Cow ao extrator. Ver a duplicação do probe. | inspect, doctor, probe e fixtures APK/DEX |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[subsystems/android/mod.rs](../../src/subsystems/android/mod.rs)**

- **Módulos** `+package` L3.

**[subsystems/android/package/axml.rs](../../src/subsystems/android/package/axml.rs)**

- **Módulos** `tests` L278.
- **Tipos** `~AxmlResult` L34, `~Value` L38, `~Attribute` L47, `~Event` L56, `StringPool` L183.
- **Implementações** `<'a> StringPool<'a>` L191.
- **Campos com visibilidade declarada** `~namespace` L48, `~name` L49, `~resource_id` L51, `~value` L52.
- **Funções, métodos e declarações importadas** `~parse` L67, `chunk_header` L106, `element` L124, `parse` L192, `get` L216, `utf8_length` L238, `utf8_string` L247, `utf16_string` L255.
- **Testes locais** `decodes_string_lengths` L282, `rejects_non_xml_and_bad_chunks` L296.
- **Constantes** `RES_STRING_POOL_TYPE` L12, `RES_XML_TYPE` L13, `RES_XML_START_NAMESPACE_TYPE` L14, `RES_XML_END_NAMESPACE_TYPE` L15, `RES_XML_START_ELEMENT_TYPE` L16, `RES_XML_END_ELEMENT_TYPE` L17, `RES_XML_CDATA_TYPE` L18, `RES_XML_RESOURCE_MAP_TYPE` L19, `UTF8_FLAG` L21, `NO_INDEX` L22, `CHUNK_HEADER` L23, `NODE_HEADER` L24, `ATTR_EXT` L25, `ATTRIBUTE_SIZE` L26, `TYPE_REFERENCE` L28, `TYPE_STRING` L29, `TYPE_INT_DEC` L30, `TYPE_INT_HEX` L31, `TYPE_INT_BOOLEAN` L32.
- **Imports e reexports** `crate::shared::codecs::binary::little_endian::{u16_at, u32_at}`, `super::*`.

**[subsystems/android/package/dex.rs](../../src/subsystems/android/package/dex.rs)**

- **Módulos** `tests` L70.
- **Tipos** `+DexHeader` L13.
- **Campos com visibilidade declarada** `+version` L15, `+file_size` L16, `+class_defs` L17.
- **Funções, métodos e declarações importadas** `~parse` L20, `~is_dex_entry` L60.
- **Testes locais** `recognizes_multidex_names` L74, `validates_header_and_checksum` L89.
- **Constantes** `HEADER_SIZE` L7, `ENDIAN_CONSTANT` L8.
- **Imports e reexports** `crate::shared::algorithms::checksum::adler32`, `crate::shared::codecs::binary::little_endian::u32_at`, `super::*`.

**[subsystems/android/package/manifest.rs](../../src/subsystems/android/package/manifest.rs)**

- **Módulos** `tests` L202.
- **Tipos** `AndroidAttr` L17, `+Manifest` L44.
- **Campos com visibilidade declarada** `+package` L45, `+version_code` L46, `+version_name` L47, `+min_sdk` L49, `+target_sdk` L50, `+launcher_activity` L52, `+activities` L54.
- **Funções, métodos e declarações importadas** `~parse` L57, `plain` L137, `find` L147, `string` L157, `int` L164, `sdk` L171, `qualify` L180, `is_package_name` L191.
- **Testes locais** `qualifies_activity_names_like_android` L206, `validates_package_names` L213.
- **Constantes** `ANDROID_NS` L9, `MAX_DEPTH` L10, `ACTION_MAIN` L12, `CATEGORY_LAUNCHER` L13, `NAME` L22, `VERSION_CODE` L26, `VERSION_NAME` L30, `MIN_SDK` L34, `TARGET_SDK` L38.
- **Imports e reexports** `super::axml::{self, Attribute, Event, Value}`, `super::*`.

**[subsystems/android/package/mod.rs](../../src/subsystems/android/package/mod.rs)**

- **Módulos** `axml` L17, `dex` L18, `manifest` L19, `tests` L315.
- **Tipos** `+ErrorKind` L52, `+ApkError` L73, `+DexFile` L111, `+NativeLibrary` L117, `+Inventory` L137, `Budget` L290.
- **Implementações** `ErrorKind` L60, `ApkError` L78, `fmt::Display for ApkError` L87, `std::error::Error for ApkError` L93, `From<ZipError> for ApkError` L95, `NativeLibrary` L129, `Inventory` L146, `Budget` L292.
- **Campos com visibilidade declarada** `+kind` L74, `+message` L75, `+name` L112, `+header` L113, `+abi` L118, `+known_abi` L119, `+path` L120, `+size` L121, `+stored` L123, `+data_offset` L125, `+sha256` L126, `+size` L138, `+sha256` L139, `+entries` L140, `+manifest` L141, `+dex` L142, `+native` L143.
- **Funções, métodos e declarações importadas** `+label` L61, `new` L79, `fmt` L88, `from` L96, `+page_aligned` L131, `+abis` L148, `+inspect_file` L157, `+read_file` L162, `+extract_native_library` L180, `+inspect` L213, `~inspect_with_native` L219, `native_abi` L273, `dex_order` L282, `read` L293.
- **Testes locais** `classifies_native_library_paths` L320, `orders_multidex` L328, `requires_a_manifest` L335, `rejects_invalid_manifest_and_dex` L342.
- **Constantes** `+MAX_APK_SIZE` L25, `+MAX_MANIFEST_SIZE` L27, `+MAX_ENTRY_SIZE` L29, `+MAX_TOTAL_EXTRACTED` L31, `+LIBRARY_ALIGNMENT` L35, `MANIFEST` L37, `KNOWN_ABIS` L40.
- **Imports e reexports** `std::fmt`, `std::fs::File`, `std::io::Read`, `std::path::Path`, `crate::core::constants::units::MIB`, `crate::shared::algorithms::digest::sha256_hex`, `crate::shared::codecs::zip::{Entry, Method, ZipArchive, ZipError, ZipErrorKind}`, `dex::DexHeader`, `manifest::Manifest`, `super::*`, `crate::shared::codecs::zip::tests::build`.

</details>

### Execução

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [subsystems/execution/abi.rs](../../src/subsystems/execution/abi.rs) | Contém as variantes de assinatura, aridade, callback e passagem de argc/argv/envp. A invocação final é unsafe e requer assinatura, memória e callbacks vivos. Caminho quente de entrada. | abi, abi_probe, arm64_bench |
| [subsystems/execution/abi_mixed.S](../../src/subsystems/execution/abi_mixed.S) | Adapta os argumentos mistos Darwin para a ABI Android, callback em x7, argumentos estreitos na pilha e extensão do retorno. Uma chamada ao destino por invocação. | abi, abi_probe, arm64_bench |
| [subsystems/execution/loader.rs](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/loader.rs) | LoadedImage possui a reserva e eventual provedor. Mapeia segmentos e stubs, faz binding, sela RELRO, coordena init/fini, resolve endereço para a ABI e consome o dono na liberação. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/mod.rs](../../src/subsystems/execution/mod.rs) | Seleciona APIs expostas de execução. ELF e loader são internos ao crate; process e tls são consumidos fora dele. | compilação da biblioteca, CLI e driver diferencial |
| [subsystems/execution/process.rs](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/process.rs) | Monta auxv/pilha, escolhe perfis, mapeia PIE/intérprete, publica pages e entra no worker. A composição e o contrato físico de entrada mudam por razões distintas. Há caminhos cooperativo e sem retorno. | process_entry, bionic_resources, bootstrap e threads Bionic |
| [subsystems/execution/runner.rs](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/runner.rs) | Lê com limite, verifica provedor, valida imagem e proteção real, chama init/função/fini e relata cada etapa ao escritor. A ordem do relato e seu estado antes de um trap fazem parte da interface. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/tls.rs](../../src/subsystems/execution/tls.rs) | Oferece ao harness estratégias e medições de janela, carga e concorrência. Usa ProcessImage e LoadedImage para medir a operação real e conferir/liberar o mapeamento. | thread_pointer/tests, tls_window e AET-090 |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[subsystems/execution/abi.rs](../../src/subsystems/execution/abi.rs)**

- **Módulos** `tests` L234.
- **Tipos** `+MixedIntegers` L23, `+Invocation` L63, `+HostCallback` L76, `+ArityError` L134, `+ProcessArguments` L200.
- **Implementações** `MixedIntegers` L32, `PartialEq for MixedIntegers` L50, `Eq for MixedIntegers` L56, `PartialEq for HostCallback` L79, `Eq for HostCallback` L85, `Invocation<'_>` L87, `fmt::Display for ArityError` L136, `std::error::Error for ArityError` L146.
- **Campos com visibilidade declarada** `+signed` L24, `+unsigned` L25, `+words` L26, `+callback` L27, `+stack_signed` L28, `+stack_unsigned` L29, `+argc` L201, `+argv` L202, `+envp` L203.
- **Funções, métodos e declarações importadas** `aether_call_mixed_integers` L14, `values` L33, `eq` L51, `eq` L80, `+check` L89, `+declaration` L97, `+render` L117, `fmt` L137, `~call` L158, `~call_lifecycle` L213.
- **Testes locais** `describes_the_supported_signatures` L238, `rejects_arity_outside_the_scope` L250.
- **Constantes** `+MAX_ARGS` L59.
- **Imports e reexports** `std::fmt`, `super::*`.
- **Locais com unsafe** 13, 158, 163, 213, 215.
- **ABI C explícita** 13, 17, 27, 76, 166, 170, 174, 184, 188, 218, 226.
- **Assembly, dados incluídos ou macros de estado/geração** 11.

**[subsystems/execution/abi_mixed.S](../../src/subsystems/execution/abi_mixed.S)**

- **Rótulos, macros e entradas nomeadas** `_aether_call_mixed_integers` L6.

**[subsystems/execution/loader.rs](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/loader.rs)**

- **Módulos** `tests` L353.
- **Tipos** `+LoadError` L28, `+LoadedImage` L56.
- **Implementações** `fmt::Display for LoadError` L39, `std::error::Error for LoadError` L52, `LoadedImage` L66.
- **Funções, métodos e declarações importadas** `fmt` L40, `+load` L68, `map` L102, `~map_segments` L107, `~map_segments_with_code` L111, `bind` L161, `+initialize` L226, `+finalize` L245, `+dependency` L258, `+relative_value` L262, `+base` L266, `+len` L270, `address_of` L276, `+regions` L282, `+call` L301, `+release` L319, `relocated_value` L337, `protection_for` L342.
- **Testes locais** `nonzero_first_page_and_wrapping_signed_addends` L356.
- **Imports e reexports** `std::fmt`, `std::io`, `super::abi::{ArityError, Invocation, ProcessArguments}`, `super::elf::{ElfImage, LoadSegment, PAGE_SIZE, RelocationSource, Symbol}`, `crate::platform::memory::{self, Protection, Region, Reservation}`, `super::relocated_value`.
- **Locais com unsafe** 226, 231, 234, 245, 248, 254, 301, 314.

**[subsystems/execution/mod.rs](../../src/subsystems/execution/mod.rs)**

- **Módulos** `+abi` L3, `~elf` L4, `~loader` L5, `+process` L6, `+runner` L7, `+tls` L8.

**[subsystems/execution/process.rs](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/process.rs)**

- **Tipos** `Invocation` L37, `Profile` L185.
- **Funções, métodos e declarações importadas** `aether_enter_fixture` L30, `initial_stack` L44, `+art_file_relro` L121, `+probe` L132, `+measure_original_prefix` L160, `+bootstrap_worker` L196, `+launch_worker` L228, `probe_impl` L259, `bionic_worker_boundary` L473, `bionic_boundary` L480, `+measure_thread_pointer` L490.
- **Constantes** `AT_AETHER_TEST_RETURN` L35, `+PROBE_INTERP` L116, `+BIONIC_INTERP` L117.
- **Imports e reexports** `super::{elf::{PAGE_SIZE, ProcessImage}, loader::LoadedImage}`, `crate::platform::memory::{Protection, Reservation}`, `crate::platform::thread_pointer::Strategy`, `std::{ffi::CString, io, io::Write}`, `crate::subsystems::linux::{ImagePage, ImagePurpose}`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::process::entropy`, `crate::platform::thread_pointer::DALVIKVM`, `crate::platform::thread_pointer::add_linux_gates`, `crate::platform::thread_pointer::art_relro`, `crate::platform::thread_pointer::current_cell`, `crate::platform::thread_pointer::in_session`, `crate::platform::thread_pointer::measure_window`, `crate::platform::thread_pointer::prepare`, `crate::platform::thread_pointer::prepare_dalvikvm`, `crate::platform::thread_pointer::prepare_with`, `crate::platform::thread_pointer::reset_x18`, `crate::shared::algorithms::digest::sha256_hex`, `crate::subsystems::linux::check_art_address_space`, `crate::subsystems::linux::inherit_streams`, `crate::subsystems::linux::prepare_signals`, `crate::subsystems::linux::publish_image`, `crate::subsystems::linux::run_thread`, `crate::subsystems::linux::set_guest_cwd`, `crate::subsystems::linux::set_guest_name`, `crate::subsystems::linux::set_trace`, `crate::subsystems::linux::start_bootstrap_timer`.
- **Locais com unsafe** 29, 132, 140, 160, 168, 196, 206, 228, 240, 259, 440, 446, 454.
- **ABI C explícita** 29, 473.
- **Assembly, dados incluídos ou macros de estado/geração** 12, 447.

**[subsystems/execution/runner.rs](https://github.com/DIMAAGR/Aether/blob/577c10cd18510dde23d3d1bd210734626765726c/src/subsystems/execution/runner.rs)**

- **Tipos** `+RunnerError` L23.
- **Implementações** `RunnerError` L35, `fmt::Display for RunnerError` L51.
- **Funções, métodos e declarações importadas** `+class` L36, `fmt` L52, `+call` L74, `+call_image` L98, `execute` L108, `read_provider` L360, `read_limited` L384, `read_file` L389.
- **Constantes** `MAX_LISTED_RELOCATIONS` L20.
- **Imports e reexports** `std::fmt`, `std::fs::File`, `std::io::{self, Read, Write}`, `std::os::unix::fs::OpenOptionsExt`, `std::path::Path`, `super::abi::{ArityError, Invocation, ProcessArguments}`, `super::elf::{AddressPlace, ElfError, ElfImage, MAX_FILE_SIZE, RelocationSource}`, `super::loader::{LoadError, LoadedImage}`, `crate::core::foundation::FailureClass`, `crate::platform::memory`, `crate::shared::algorithms::digest::sha256_hex`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::process::arguments`.
- **Dependências qualificadas externas** `libc::O_NOFOLLOW`, `libc::O_NONBLOCK`.
- **Locais com unsafe** 313, 331, 336.

**[subsystems/execution/tls.rs](../../src/subsystems/execution/tls.rs)**

- **Tipos** `+Load` L34.
- **Campos com visibilidade declarada** `+nanos` L36, `+sites` L38, `+stub_bytes` L40.
- **Funções, métodos e declarações importadas** `+measure_window` L13, `+measure_window_threads` L23, `+measure_load` L45.
- **Imports e reexports** `super::{elf::ProcessImage, loader::LoadedImage}`, `crate::platform::thread_pointer`, `std::{io, time::Instant}`, `crate::platform::thread_pointer::Strategy`, `crate::platform::thread_pointer::{Component, measure_component}`.

</details>

### Admissão ELF

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [subsystems/execution/elf/dynamic.rs](../../src/subsystems/execution/elf/dynamic.rs) | Interpreta tags e valida dependências, tabelas e ciclo de vida. As estruturas resultantes são anexadas à imagem durante a admissão. Rejeita requisitos fora do perfil. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/elf/error.rs](../../src/subsystems/execution/elf/error.rs) | Define categorias e mensagens de admissão/resolução. Helpers formatam erros na origem, posteriormente classificados pelo runner. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/elf/headers.rs](../../src/subsystems/execution/elf/headers.rs) | Valida ELF64/AArch64, tabela de programas, intervalos, permissões e alinhamento. A variante de processo admite as estruturas necessárias à entrada PIE. Nenhum mapeamento aqui. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/elf/mod.rs](../../src/subsystems/execution/elf/mod.rs) | Modela PT_LOAD, spans, limites e imagens de biblioteca ou processo. O buffer tomado por empréstimo preserva a origem dos bytes validados e depois carregados. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/elf/relocations.rs](../../src/subsystems/execution/elf/relocations.rs) | Valida RELA, PT_GNU_RELRO, destino e classificação do addend. O parse precede a escrita. Distingue valor relativo válido de endereço necessariamente dereferenciável. | segments, relocations, imports, lifecycle, probe |
| [subsystems/execution/elf/symbols.rs](../../src/subsystems/execution/elf/symbols.rs) | Pesquisa GNU hash, lê nomes e símbolos nos limites das tabelas, resolve exports e fontes de relocações. O símbolo guarda valor e identidade descritiva; o uso exige a imagem correspondente. | segments, relocations, imports, lifecycle, probe |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[subsystems/execution/elf/dynamic.rs](../../src/subsystems/execution/elf/dynamic.rs)**

- **Implementações** `ElfImage<'_>` L68.
- **Funções, métodos e declarações importadas** `~parse_dynamic` L69, `lifecycle_array` L210.
- **Constantes** `DYN_SIZE` L9, `DT_NULL` L10, `DT_NEEDED` L11, `DT_PLTRELSZ` L12, `DT_PLTGOT` L13, `DT_HASH` L14, `DT_STRTAB` L15, `DT_SYMTAB` L16, `DT_RELA` L17, `DT_RELASZ` L18, `DT_RELAENT` L19, `DT_STRSZ` L20, `DT_SYMENT` L21, `DT_INIT` L22, `DT_FINI` L23, `DT_SONAME` L24, `DT_RPATH` L25, `DT_REL` L26, `DT_RELSZ` L27, `DT_RELENT` L28, `DT_PLTREL` L29, `DT_DEBUG` L30, `DT_TEXTREL` L31, `DT_JMPREL` L32, `DT_BIND_NOW` L33, `DT_INIT_ARRAY` L34, `DT_FINI_ARRAY` L35, `DT_INIT_ARRAYSZ` L36, `DT_FINI_ARRAYSZ` L37, `DT_RUNPATH` L38, `DT_FLAGS` L39, `DT_PREINIT_ARRAY` L40, `DT_PREINIT_ARRAYSZ` L41, `DT_RELRSZ` L42, `DT_RELR` L43, `DT_RELRENT` L44, `DT_ANDROID_REL` L45, `DT_ANDROID_RELSZ` L46, `DT_ANDROID_RELA` L47, `DT_ANDROID_RELASZ` L48, `DT_ANDROID_RELR` L49, `DT_ANDROID_RELRSZ` L50, `DT_ANDROID_RELRENT` L51, `DT_GNU_HASH` L52, `DT_VERSYM` L53, `DT_RELACOUNT` L54, `DT_RELCOUNT` L55, `DT_FLAGS_1` L56, `DT_VERDEF` L57, `DT_VERDEFNUM` L58, `DT_VERNEED` L59, `DT_VERNEEDNUM` L60, `MAX_LIFECYCLE_ENTRIES` L63, `DF_TEXTREL` L65, `DF_STATIC_TLS` L66.
- **Imports e reexports** `crate::shared::codecs::binary::little_endian::u64_at`, `super::error::{format_err, unsupported}`, `super::symbols::SYM_SIZE`, `super::{DynamicTables, ElfError, ElfImage, RelocationSource}`.

**[subsystems/execution/elf/error.rs](../../src/subsystems/execution/elf/error.rs)**

- **Tipos** `+ErrorKind` L7, `+ElfError` L33.
- **Implementações** `ErrorKind` L20, `ElfError` L38, `fmt::Display for ElfError` L47, `std::error::Error for ElfError` L53.
- **Campos com visibilidade declarada** `+kind` L34, `+message` L35.
- **Funções, métodos e declarações importadas** `+label` L21, `~new` L39, `fmt` L48, `~format_err` L55, `~unsupported` L59.
- **Imports e reexports** `std::fmt`.

**[subsystems/execution/elf/headers.rs](../../src/subsystems/execution/elf/headers.rs)**

- **Módulos** `tests` L326.
- **Tipos** `Header` L36, `~ProgramHeaders` L108.
- **Campos com visibilidade declarada** `+segments` L109, `+dynamic` L110, `+relro` L111, `+executable_stack_requested` L112, `+interpreter` L113, `+entry` L114, `+phoff` L115, `+phnum` L116.
- **Funções, métodos e declarações importadas** `parse_header` L41, `~parse` L119, `validate_load` L221, `machine_name` L314, `header` L342, `load` L417.
- **Testes locais** `rejects_non_elf_and_truncated_header` L331, `rejects_wrong_abi_before_reading_segments` L357, `process_admission_validates_entry_and_interpreter_before_mapping` L377, `load_admission_follows_16k_contract` L445, `segments_must_not_share_a_host_page` L465.
- **Constantes** `EHDR_SIZE` L11, `PHDR_SIZE` L12, `MAX_PHDRS` L13, `EM_AARCH64` L15, `ET_DYN` L16, `ELFOSABI_SYSV` L17, `ELFOSABI_LINUX` L18, `PT_NULL` L20, `PT_LOAD` L21, `PT_DYNAMIC` L22, `PT_INTERP` L23, `PT_NOTE` L24, `PT_PHDR` L25, `PT_TLS` L26, `PT_GNU_EH_FRAME` L27, `PT_GNU_STACK` L28, `PT_GNU_RELRO` L29, `PT_GNU_PROPERTY` L30, `PF_X` L32, `PF_W` L33, `PF_R` L34, `R` L428, `RX` L433, `RWX` L438.
- **Imports e reexports** `crate::core::constants::units::{KIB, MIB}`, `crate::shared::codecs::binary::little_endian::{u16_at, u32_at, u64_at}`, `super::error::{format_err, unsupported}`, `super::{ElfError, ErrorKind, LoadSegment, MAX_IMAGE_SPAN, MAX_VADDR_END, PAGE_SIZE, SegmentFlags}`, `super::super::ElfImage`, `super::*`, `super::super::ProcessImage`.

**[subsystems/execution/elf/mod.rs](../../src/subsystems/execution/elf/mod.rs)**

- **Módulos** `dynamic` L17, `error` L18, `headers` L19, `relocations` L20, `symbols` L21.
- **Tipos** `+SegmentFlags` L49, `+LoadSegment` L67, `DynamicTables` L121, `~ProcessImage` L129, `+ElfImage` L189.
- **Implementações** `fmt::Display for SegmentFlags` L55, `LoadSegment` L76, `<'a> ProcessImage<'a>` L139, `<'a> ElfImage<'a>` L203.
- **Campos com visibilidade declarada** `+read` L50, `+write` L51, `+execute` L52, `+bytes` L130, `+segments` L131, `+interpreter` L132, `+entry` L133, `+phdr` L134, `+phnum` L135, `+relro` L136.
- **Funções, métodos e declarações importadas** `~check_library_headers` L43, `fmt` L56, `+vaddr` L77, `+end` L82, `+memsz` L87, `+offset` L91, `+filesz` L95, `+align` L99, `+flags` L103, `+page_range` L108, `contains_file_range` L112, `+parse` L140, `+parse` L206, `+segments` L234, `+relocations` L239, `+relro` L244, `+executable_stack_requested` L251, `+soname` L255, `+needed` L259, `+initializers` L264, `+finalizers` L270, `+versioned_symbols` L274, `~bytes` L278, `+page_span` L283, `read_vaddr` L291, `+align_down` L302, `+align_up` L306.
- **Constantes** `+PAGE_SIZE` L29, `+MAX_FILE_SIZE` L32, `+MAX_VADDR_END` L36, `+MAX_IMAGE_SPAN` L40.
- **Imports e reexports** `std::fmt`, `crate::core::constants::units::{KIB, MIB}`, `error::{ElfError, ErrorKind}`, `error::{format_err, unsupported}`, `relocations::{AddressPlace, Relocation, RelocationSource, Relro}`, `symbols::Symbol`.

**[subsystems/execution/elf/relocations.rs](../../src/subsystems/execution/elf/relocations.rs)**

- **Módulos** `tests` L257.
- **Tipos** `+RelocationSource` L27, `+Relocation` L35, `+AddressPlace` L60, `+Relro` L76.
- **Implementações** `Relocation` L41, `Relro` L81, `ElfImage<'_>` L124.
- **Funções, métodos e declarações importadas** `+offset` L43, `+addend` L49, `+source` L53, `+vaddr` L82, `+end` L87, `+page_range` L94, `~validate_relro` L100, `~parse_rela` L126, `validate_target` L193, `place_of` L218, `relocation_name` L240, `segment` L261.
- **Testes locais** `relro_must_lie_inside_one_writable_segment` L277.
- **Constantes** `RELA_SIZE` L10, `WORD` L11, `MAX_RELOCATIONS` L13, `R_AARCH64_ABS64` L15, `R_AARCH64_COPY` L16, `R_AARCH64_GLOB_DAT` L17, `R_AARCH64_JUMP_SLOT` L18, `R_AARCH64_RELATIVE` L19, `R_AARCH64_TLS_DTPMOD` L20, `R_AARCH64_TLS_DTPREL` L21, `R_AARCH64_TLS_TPREL` L22, `R_AARCH64_TLSDESC` L23, `R_AARCH64_IRELATIVE` L24.
- **Imports e reexports** `crate::shared::codecs::binary::little_endian::u64_at`, `super::error::{format_err, unsupported}`, `super::{ElfError, ElfImage, LoadSegment, Symbol, align_down, align_up}`, `super::super::SegmentFlags`, `super::*`.

**[subsystems/execution/elf/symbols.rs](../../src/subsystems/execution/elf/symbols.rs)**

- **Módulos** `tests` L204.
- **Tipos** `+Symbol` L22, `RawSymbol` L44.
- **Implementações** `Symbol` L28, `ElfImage<'_>` L53.
- **Funções, métodos e declarações importadas** `+name` L29, `+value` L34, `+size` L38, `+find_function` L58, `~absolute_symbol` L95, `~read_string` L115, `string_at` L119, `read_symbol` L132, `gnu_lookup` L150, `gnu_hash` L198.
- **Testes locais** `gnu_hash_matches_reference_values` L208.
- **Constantes** `~SYM_SIZE` L9, `STT_FUNC` L11, `STB_GLOBAL` L12, `STB_WEAK` L13, `STV_DEFAULT` L14, `STV_PROTECTED` L15, `SHN_UNDEF` L16, `SHN_LORESERVE` L17.
- **Imports e reexports** `crate::shared::codecs::binary::little_endian::{u16_at, u32_at, u64_at}`, `super::RelocationSource`, `super::error::{format_err, unsupported}`, `super::{ElfError, ElfImage, ErrorKind}`, `super::*`.

</details>

### Personalidade Linux

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [subsystems/linux/descriptors.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/descriptors.rs) | Mapeia caminhos e números Linux em objetos File/Proc; possui cursor, flags, aliases e exportações. Arc mantém o mesmo arquivo vivo após reuso do número e permite mapear sem reabrir caminho. | linux_memory, linux_threads e bootstrap Bionic |
| [subsystems/linux/memory.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs) | AddressSpace administra mapas, pinagens, backings, imagens cedidas e nomes. Implementa contratos de mmap/proteção/remap/advice, fotos de residência e dados para ProcFS. Só as páginas autorizadas entram. | M00, linux_memory, procura de regiões e AET-094 |
| [subsystems/linux/mod.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs) | API de publicação, estado por processo, handlers de arquivo/relógio, dispatch, símbolos FFI e encerramento. O dispatcher usa a tabela implícita no match. Separar por contrato conservando guards e errno. | linux_memory, linux_threads e bootstrap Bionic |
| [subsystems/linux/procfs.rs](../../src/subsystems/linux/procfs.rs) | Materializa stat/maps/status/smaps_rollup da sessão em bytes, com metadados e campos condicionais. Formatação depende da visão autorizada, TIDs, nome e dados de residência. | m03, ProcFS e high-heap APEX com 0004 |
| [subsystems/linux/runtime.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/runtime.rs) | Guarda cwd da sessão, nome do processo e nome por thread. Emula uname, limites e prctl do perfil; copia resultados sob verificação de memória. | m03, ProcFS e high-heap APEX com 0004 |
| [subsystems/linux/signals.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/signals.rs) | Gerencia ações, máscaras, intervalos de código, TLS e altstack. Traduz frame Linux/Darwin e restaura contexto na entrega. Manter o handler independente de operações bloqueantes introduzidas pelo refatoração. | signal_context, SCS e bootstrap com x18 auditado |
| [subsystems/linux/sockets.rs](../../src/subsystems/linux/sockets.rs) | Implementa o resultado do perfil para datagrama Unix indisponível e consulta de opção sobre descritor virtual. Não cria sockets. Flags e família são Linux. | linux_memory, linux_threads e bootstrap Bionic |
| [subsystems/linux/streams.rs](../../src/subsystems/linux/streams.rs) | Valida iovecs e limites, empresta o descritor e copia bytes sob autorização antes de soltar a guarda e escrever no host. Erros de I/O reconhecidos viram errno Linux. | linux_memory, linux_threads e bootstrap Bionic |
| [subsystems/linux/threads.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/threads.rs) | Mantém TIDs, associação a pthread, pin de pilha, clear_child_tid e filas futex. Usa atomics, canais na criação, condvar e RAII no término da thread. Define três dos cinco destinos C na ponte. | linux_memory, linux_threads e bootstrap Bionic |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[subsystems/linux/descriptors.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/descriptors.rs)**

- **Módulos** `tests` L452.
- **Tipos** `Content` L24, `Descriptor` L29, `~Descriptors` L37.
- **Implementações** `Descriptors` L45.
- **Funções, métodos e declarações importadas** `absolute` L17, `~new` L46, `~publish_filesystem` L56, `~filesystem` L68, `~filesystem_by_path` L80, `~publish` L95, `~inherit_streams` L107, `~has_path` L132, `~alias` L136, `~by_path` L147, `~link` L152, `~open` L160, `~open_proc` L164, `open_inner` L172, `~resolve` L238, `~readable` L245, `~materialize` L251, `~proc_node` L264, `~resolve_io` L271, `~publish_relro` L278, `~mapping_file` L295, `~set_fd_flags` L305, `~fcntl` L313, `~close` L324, `~available` L332, `~seek` L356, `~read` L409.
- **Testes locais** `export_does_not_open_host_paths_and_resolved_handle_survives_reuse` L456.
- **Constantes** `EBADF` L7, `EACCES` L8, `EMFILE` L9, `NO_ENTRY` L10, `O_NOFOLLOW` L11, `O_LARGEFILE` L12, `O_CLOEXEC` L13, `O_PATH` L14, `O_DIRECTORY` L15, `SUPPORTED` L178.
- **Imports e reexports** `std::collections::BTreeMap`, `std::fs::File`, `std::os::unix::fs::FileExt`, `std::sync::Arc`, `super::*`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::process::inherited_streams`.

**[subsystems/linux/memory.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/memory.rs)**

- **Módulos** `tests` L1206, `image_tests` L1430.
- **Tipos** `~AddressSpace` L65, `Backing` L77, `~FileMapping` L85, `FileView` L92, `Mapping` L99, `~ImagePage` L109, `~ImagePurpose` L117, `Outside` L126.
- **Implementações** `AddressSpace` L158.
- **Campos com visibilidade declarada** `+file` L86, `+relro` L87, `+name` L88, `~address` L110, `~purpose` L111, `~bss` L112, `~image` L113.
- **Funções, métodos e declarações importadas** `page_align` L135, `protection` L141, `host` L153, `~new` L159, `~check_art_address_space` L172, `~initial_sp` L176, `~virtual_size` L180, `~residency` L184, `~set_initial_sp` L211, `~views` L224, `describe_range` L260, `~initial_stack_size` L296, `~publish_image` L305, `~pin_stack` L323, `~unpin_stack` L327, `~stack_conflicts` L331, `~pin_thread_mapping` L341, `~unpin_thread_mapping` L383, `check_thread_backing` L387, `check_unpinned` L398, `overlaps_immutable_file` L406, `image_pages` L417, `protect_image` L422, `outside` L484, `remove` L510, `clear_names` L552, `insert` L569, `~mmap` L590, `~map` L594, `~accessible` L751, `~atomic_word` L778, `~mprotect` L791, `~madvise` L891, `~msync_probe` L982, `mapped_prefix` L1010, `~munmap` L1020, `~mremap` L1055, `~name` L1125, `call` L1212.
- **Testes locais** `guest_ranges_track_mapping_protection_and_release` L1223, `dontneed_zeroes_mixed_runs_and_keeps_their_protection` L1278, `linux_argument_errors_come_before_the_profile` L1323, `mremap_moves_guest_pages_and_checks_the_source_first` L1366, `host_memory_is_outside_the_guest` L1416, `procfs_only_observes_authorized_guest_regions` L1435, `protects_guest_image_by_purpose_and_seal` L1467.
- **Constantes** `+PAGE_SIZE` L25, `~MUNMAP` L27, `~MREMAP` L28, `~MMAP` L29, `~MPROTECT` L30, `~PRCTL` L31, `ENOMEM` L33, `EFAULT` L34, `EACCES` L35, `EBADF` L36, `EINVAL` L37, `PROT_READ` L39, `PROT_WRITE` L40, `PROT_EXEC` L41, `PROT_ARM64` L43, `PROT_GROWSDOWN` L44, `PROT_GROWSUP` L45, `MAP_TYPE` L47, `MAP_SHARED` L48, `MAP_PRIVATE` L49, `MAP_SHARED_VALIDATE` L50, `MAP_FIXED` L51, `MAP_ANONYMOUS` L52, `MAP_NORESERVE` L53, `MREMAP_MAYMOVE` L55, `MREMAP_FIXED` L56, `MREMAP_DONTUNMAP` L57, `PR_SET_VMA` L59, `PR_SET_VMA_ANON_NAME` L60, `RW` L1209, `ANON` L1210.
- **Imports e reexports** `super::Pending`, `crate::platform::memory::{Protection, Reservation, anonymous, file, protection_at, residency::ResidentPages}`, `crate::platform::thread_pointer::publish_fixed_code`, `std::fs::File`, `std::ops::Range`, `std::os::fd::AsFd`, `std::os::unix::fs::MetadataExt`, `std::sync::Arc`, `super::procfs::Map`, `super::*`, `crate::platform::memory::{Reservation, protection_at}`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::memory::copy::read`, `crate::platform::memory::protection_at`, `crate::platform::memory::protections`, `crate::platform::process::is_initial_thread`, `crate::shared::testing::isolated`.
- **Locais com unsafe** 204, 454, 667, 708, 714, 846, 863, 911, 977, 1045, 1116, 1288, 1312, 1453.

**[subsystems/linux/mod.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/mod.rs)**

- **Módulos** `descriptors` L7, `memory` L8, `procfs` L9, `runtime` L10, `signals` L11, `sockets` L12, `streams` L13, `threads` L14, `tests` L702.
- **Tipos** `+Pending` L39.
- **Implementações** `std::fmt::Display for Pending` L41, `std::error::Error for Pending` L47.
- **Funções, métodos e declarações importadas** `~publish_image` L27, `fmt` L42, `~start_bootstrap_timer` L55, `~set_trace` L59, `trace_enabled` L63, `~inherit_streams` L67, `~prepare_signals` L74, `~set_guest_name` L78, `~set_guest_cwd` L82, `~check_art_address_space` L86, `+signal_fixture` L100, `+publish_readonly_file` L111, `+publish_file_alias` L119, `+publish_filesystem` L127, `+publish_file_relro` L135, `with_path` L142, `openat` L176, `faccessat` L186, `getrandom` L206, `scheduler` L232, `affinity` L248, `clock_gettime` L277, `gettimeofday` L310, `fstat` L336, `fstatfs` L348, `statfs` L357, `write_filesystem` L368, `fstatat` L381, `readlinkat` L404, `write_stat` L435, `write_stat_bytes` L477, `available` L491, `read` L509, `+syscall` L544, `+effective_protection` L647, `aether_linux_svc` L654, `aether_linux_clone` L685.
- **Testes locais** `real_clocks_write_arm64_timestamp_and_reject_invalid_destinations` L706.
- **Constantes** `SET_TID_ADDRESS` L23, `GETPID` L33, `GUEST_UID` L34, `GETTID` L35.
- **Estáticos, TLS e símbolos de dados** `SPACE` L50, `FILES` L51, `TRACE` L52, `BOOTSTRAP_START` L53.
- **Imports e reexports** `crate::platform::process`, `std::sync::Mutex`, `std::sync::atomic::{AtomicBool, Ordering}`, `crate::platform::memory::copy`, `descriptors::Descriptors`, `threads::run as run_thread`, `memory::PAGE_SIZE`, `memory::{AddressSpace, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL}`, `memory::{ImagePage, ImagePurpose}`, `std::os::unix::fs::MetadataExt`, `super::*`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::memory::protection_at`, `crate::platform::thread_pointer::reset_x18`.
- **Locais com unsafe** 27, 100, 226, 270, 303, 329, 374, 427, 484, 502, 537, 653, 654, 656, 684, 685, 687.
- **ABI C explícita** 654, 685.

**[subsystems/linux/procfs.rs](../../src/subsystems/linux/procfs.rs)**

- **Tipos** `~Node` L6, `~Map` L138.
- **Implementações** `Node` L13, `Map` L148.
- **Campos com visibilidade declarada** `+range` L139, `+protection` L140, `+name` L141, `+offset` L142.
- **Funções, métodos e declarações importadas** `~at` L14, `~path` L24, `~metadata` L33, `~render` L50, `render_memory` L58, `stat` L116, `~new` L149, `maps` L162.
- **Imports e reexports** `super::{Pending, memory::AddressSpace, runtime, threads}`, `std::{io::Write, ops::Range}`, `super::memory::PAGE_SIZE`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::process::pid`.

**[subsystems/linux/runtime.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/runtime.rs)**

- **Funções, métodos e declarações importadas** `~set_cwd` L16, `~getcwd` L24, `~name` L37, `~process_name` L42, `~set_name` L46, `~thread_name` L56, `~uname` L87, `~getrlimit` L104, `write_result` L128.
- **Constantes** `RLIMIT_STACK` L105.
- **Estáticos, TLS e símbolos de dados** `PROCESS_NAME` L9, `CWD` L10, `NAME` L13.
- **Imports e reexports** `super::{Pending, SPACE}`, `crate::platform::memory::copy`, `std::{cell::Cell, sync::{Mutex, OnceLock}}`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::process::is_initial_thread`.
- **Locais com unsafe** 65, 121, 134.
- **Assembly, dados incluídos ou macros de estado/geração** 12.

**[subsystems/linux/signals.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/signals.rs)**

- **Tipos** `Installed` L11, `Action` L141, `ActionSlot` L147, `GuestContext` L453, `FpContext` L464.
- **Implementações** `ActionSlot` L263.
- **Funções, métodos e declarações importadas** `~sigaltstack` L19, `restore` L106, `~detach` L120, `~inherited_mask` L170, `~initialize_inherited_mask` L174, `~worker` L180, `~add_code` L185, `~remove_code` L199, `code_range` L207, `host_signal` L215, `host_mask` L250, `guest_mask` L257, `load` L264, `store` L272, `~sigaction` L280, `~tgkill` L352, `~sigtimedwait` L369, `~sigprocmask` L408, `deliver` L473.
- **Constantes** `ONSTACK` L6, `DISABLE` L7, `MINIMUM` L8, `SIZE` L9, `SA_SIGINFO` L133, `SA_UNSUPPORTED` L134, `SA_EXPOSE_TAGBITS` L135, `SA_ONSTACK` L136, `SA_RESTART` L137, `UNCATCHABLE` L138, `MAX_CODE_RANGES` L160.
- **Estáticos, TLS e símbolos de dados** `ALT` L16, `ACTIONS` L152, `SIGNAL_WORKER` L159, `EXECUTABLE` L161, `MASK` L165, `STACK_START` L166, `STACK_END` L167.
- **Imports e reexports** `super::{Pending, SPACE}`, `crate::platform::{memory::copy, signals::AltStack}`, `std::{cell::RefCell, ops::Range}`, `std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed}`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::process::pid`, `crate::platform::signals::Handler`, `crate::platform::signals::action`, `crate::platform::signals::default_delivery`, `crate::platform::signals::set_mask`, `crate::platform::signals::wait`, `crate::platform::thread_pointer::read_x18`, `crate::platform::thread_pointer::write_x18`.
- **Dependências qualificadas externas** `libc::SIGABRT`, `libc::SIGALRM`, `libc::SIGBUS`, `libc::SIGCHLD`, `libc::SIGCONT`, `libc::SIGFPE`, `libc::SIGHUP`, `libc::SIGILL`, `libc::SIGINT`, `libc::SIGIO`, `libc::SIGKILL`, `libc::SIGPIPE`, `libc::SIGPROF`, `libc::SIGQUIT`, `libc::SIGSEGV`, `libc::SIGSTOP`, `libc::SIGSYS`, `libc::SIGTERM`, `libc::SIGTRAP`, `libc::SIGTSTP`, `libc::SIGTTIN`, `libc::SIGTTOU`, `libc::SIGURG`, `libc::SIGUSR1`, `libc::SIGUSR2`, `libc::SIGVTALRM`, `libc::SIGWINCH`, `libc::SIGXCPU`, `libc::SIGXFSZ`, `libc::c_void`, `libc::siginfo_t`, `libc::sigset_t`, `libc::ucontext_t`.
- **Locais com unsafe** 75, 98, 110, 345, 437, 479, 481, 541, 542, 544.
- **ABI C explícita** 473, 541.
- **Assembly, dados incluídos ou macros de estado/geração** 15, 164.

**[subsystems/linux/sockets.rs](../../src/subsystems/linux/sockets.rs)**

- **Módulos** `tests` L36.
- **Funções, métodos e declarações importadas** `~create` L11, `~get_option` L23.
- **Testes locais** `reports_unavailable_datagram_family` L40.
- **Constantes** `AF_UNIX` L5, `SOCK_DGRAM` L6, `SOCK_NONBLOCK` L7, `SOCK_CLOEXEC` L8, `EAFNOSUPPORT` L9, `SOL_SOCKET` L24, `SO_DOMAIN` L25.
- **Imports e reexports** `super::Pending`, `super::*`.

**[subsystems/linux/streams.rs](../../src/subsystems/linux/streams.rs)**

- **Funções, métodos e declarações importadas** `~write` L11.
- **Constantes** `MAX_IOVECS` L7, `MAX_WRITE_SIZE` L8, `IOVEC_SIZE` L9.
- **Imports e reexports** `std::io::{IoSlice, Write}`, `super::{FILES, Pending, SPACE, copy}`.

**[subsystems/linux/threads.rs](https://github.com/DIMAAGR/Aether/blob/de3b2a4a5e97e7b94d9a573b142330e766f0f126/src/subsystems/linux/threads.rs)**

- **Tipos** `Thread` L22, `Threads` L28, `Waiter` L46, `Attachment` L89.
- **Implementações** `Drop for Attachment` L93.
- **Funções, métodos e declarações importadas** `~attached_count` L40, `~tid` L51, `~signal` L58, `~set_tid_address` L82, `drop` L94, `allocate_tid` L127, `attach` L139, `+run` L152, `~clone_bionic` L167, `aether_linux_set_thread_frame` L220, `aether_linux_teardown_frame` L225, `aether_linux_exit_thread_frame` L239, `wake` L252, `wake_in` L257, `requeue` L271, `~futex` L296.
- **Constantes** `BIONIC_THREAD_FLAGS` L168.
- **Estáticos, TLS e símbolos de dados** `THREAD` L16, `HOST_FRAME` L17, `TEARDOWN` L18, `THREADS` L33, `ATTACHED` L38, `WAITERS` L44.
- **Imports e reexports** `super::{Pending, SPACE}`, `crate::platform::{memory::copy, process}`, `std::{cell::Cell, collections::{BTreeMap, VecDeque}, ops::Range, sync::{Arc, Condvar, Mutex, atomic::{AtomicU32, AtomicUsize, Ordering}}, time::{Duration, Instant}}`.
- **Acessos qualificados internos ou à fachada, fora de imports** `crate::platform::thread_pointer::enter_guest_thread`.
- **Dependências qualificadas externas** `libc::ESRCH`.
- **Locais com unsafe** 70, 73, 118, 194, 211, 219, 224, 225, 227, 238, 239, 244, 361.
- **ABI C explícita** 220, 225, 239.
- **Assembly, dados incluídos ou macros de estado/geração** 15.

</details>

### Fachada de subsistemas

| Arquivo | Responsabilidade, posse e caminho de execução | Cobertura relacionada |
| --- | --- | --- |
| [subsystems/mod.rs](../../src/subsystems/mod.rs) | Agrupa os donos de contratos do convidado. A biblioteca define quais nomes externos atingem cada capacidade. | compilação da biblioteca, CLI e driver diferencial |

<details>
<summary>Declarações, dependências e fronteiras por arquivo</summary>

**[subsystems/mod.rs](../../src/subsystems/mod.rs)**

- **Módulos** `+android` L3, `+execution` L4, `+linux` L5.

</details>
