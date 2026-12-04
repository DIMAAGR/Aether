# Aether

**O TLS do linker Bionic passou na prova de duas threads no M3.** O bootstrap chegou à primeira syscall Linux com o ponteiro correto. A inicialização integral do Bionic segue em aberto. [TLS e custos](tasks/014-tls-e-registros.md) · [Bootstrap](tasks/012-bionic-e-linker.md)

**Compatibilidade Android para desktop. Primeiro no macOS com Apple Silicon.**

O Aether é um projeto de infraestrutura para executar APKs originais no desktop, integrar os apps ao sistema hospedeiro e testar seu comportamento pela linha de comando. A inspiração é o Wine. O Aether fornece em espaço de usuário as interfaces que o aplicativo espera encontrar, incluindo ABI, APIs e serviços Android.

O primeiro alvo é uma **CLI em Rust para macOS ARM64**. As três prioridades são fidelidade ao comportamento do Android, isolamento verificável no hospedeiro e integração com ferramentas de desenvolvimento.

> **Estado do projeto** — primeira prova de execução. A CLI carrega uma biblioteca ELF Android ARM64 de 16 KiB própria, com W^X, no Apple Silicon. Ela distingue entradas inválidas de uma falha por sinal no processo filho. O Native Probe devolveu `42` a partir do ELF carregado, com um build de controle que devolve `7`. O mesmo ELF, extraído de um APK de teste, devolveu `42` pelo mesmo runner. Com isso, o marco M00 · Native Execution está concluído. No M01 · Native Compatibility, dados inicializados, BSS e a proteção de cada segmento foram verificados. As mesmas bibliotecas também foram executadas num Android 15 de referência, com páginas de 16 KiB, por uma suíte diferencial. Os resultados, a memória e a liberação coincidem; as diferenças ficaram registradas. Relocações relativas e RELRO também funcionam, com as mesmas proteções finais do Android. [Matriz de compatibilidade](docs/compatibility/matriz.md)

## O que queremos viabilizar

- **Para quem usa apps Android**, abrir um APK em uma janela do desktop, com entrada, foco e ciclo de vida integrados ao macOS.
- **Para quem desenvolve**, reproduzir falhas pelo terminal, comparar o comportamento com um Android de referência e rodar testes headless. ADB, Logcat, `flutter run` e hot reload sem modificar o Flutter SDK são objetivos futuros, com provas próprias. Ser uma alternativa mais rápida ao Android Emulator é uma hipótese, que só será afirmada com benchmarks comparativos.
- **Para quem instala apps**, abrir um `.apk` com confirmação, instalar num container `.aet` e executá-lo por duplo clique, com launcher `.app` opcional. São interfaces sobre o mesmo runtime, planejadas para depois da primeira Activity. [Aplicativos e modos de uso](docs/architecture/aplicativos.md)
- **Para outras ferramentas**, iniciar, observar e encerrar sessões pela CLI. Uma interface estável de integração pode surgir quando houver consumidores concretos.

## Como o Aether pretende funcionar

A unidade de trabalho é o **contrato que o app exige**. Uma chamada nativa, uma transação Binder e o ciclo de vida de uma Activity precisam de evidências diferentes. A arquitetura pode reaproveitar componentes do AOSP, adaptar uma implementação existente ou fornecer comportamento equivalente com recursos do host.

| Fronteira | Responsabilidade |
| --- | --- |
| **Execução** | Carregar ELF Android, adaptar chamadas entre ABIs e executar diretamente as instruções ARM64 compatíveis. |
| **Contratos Linux e Android** | Fornecer o comportamento exigido por bibliotecas, runtime, framework e serviços. O ART Android original em ELF é a primeira rota a investigar para DEX. |
| **Integração com o host** | Aplicar as proteções reais de memória e acesso a recursos, apresentar janelas e encaminhar eventos de entrada. |

Rust sustenta a CLI, a supervisão de processos e a infraestrutura de compatibilidade. Componentes upstream entram conforme a necessidade de cada contrato. Uma sessão inicia os componentes exigidos pelo seu fluxo, sem boot de uma imagem Android ou de um kernel Linux convidado.

A CLI interpreta a solicitação e o supervisor em `core/app` controla o processo filho. No filho, `subsystems/execution` coordena a validação ELF, o mapeamento e a chamada ARM64. O loader usa a interface de memória da plataforma, que seleciona o macOS e delega a ele a aplicação e a consulta das proteções reais. [Estrutura da prova](docs/architecture/arquitetura.md#módulos-e-dependências) · [Regras de organização](RULES.md) · [Revisão da execução nativa](docs/engineering/revisao-execucao.md)

A CLI supervisiona a execução em um processo filho para conter falhas. O isolamento de arquivos, rede e IPC depende de controles impostos pelo hospedeiro e precisa passar por testes de acesso permitido e negado antes da execução de APKs de terceiros. [Arquitetura](docs/architecture/arquitetura.md) · [Modelo de segurança](docs/engineering/engenharia.md#segurança-e-recursos)

## Primeiro marco

Carregar pelo terminal uma **biblioteca ELF Android ARM64 compatível com páginas de 16 KiB**, chamar uma função exportada e conferir seu retorno no Apple Silicon. A prova também deve diagnosticar entradas inválidas e reportar falhas do processo filho. O suporte do AOSP a páginas de 16 KiB a partir do Android 15 serve de referência para esse contrato.

O [Aether Probe](docs/engineering/aether-probe.md) organiza as fixtures permanentes. O Native Probe inclui a biblioteca com argumentos e a prova que retorna `42`, executada também a partir de um APK. A sequência avança por Bionic, DEX, JNI, Activity e gráficos até o Flutter Counter App. Diagnóstico e testes diferenciais acompanham os marcos. Windows e o launcher Flutter entram depois que o caminho pela CLI estiver validado. [Roadmap técnico](docs/roadmap/roadmap.md) · [Provas do ART](docs/research/art.md#ordem-das-provas)

## Tarefas e progresso

O quadro organiza 91 tarefas em onze frentes. As AET-072 a AET-089 planejam a instalação em containers AET e os modos de desenvolvimento e automação (marcos M09 e M10), sem interromper o M01. A [AET-090](tasks/090-otimizacao-tls.md#resultados) trocou a ponte de TLS por um stub que chama o thunk TLV do Mach-O direto: a leitura caiu de 11.9 ns para 1.95 ns e o par leitura e escrita de 24.0 ns para 3.54 ns, com a ponte mantida como referência no harness. A tarefa está concluída. A contagem dos sítios no bootstrap completo passou à [AET-012](tasks/012-bionic-e-linker.md). A [AET-091](tasks/091-x18-e-shadow-call-stack.md) trata a preservação de x18 e da ShadowCallStack como fidelidade e segurança da execução. Ela é um possível bloqueio do bootstrap: uma biblioteca SCS própria devolve `42` no Android e termina com `SIGSEGV` no Aether ([R12](docs/research/registro.md#riscos)). A AET-001 verificou o build reproduzível da fixture com o NDK r28c. A AET-002 verificou os retornos `2005`, `5002` e `-6958` e as proteções efetivas `r--`, `r-x` e `rw-`. A AET-003 verificou rejeições antes do mapeamento e o relato de `SIGTRAP` no filho, com saída 5 na CLI. A AET-065 executou o Native Probe com `aether probe`: `42` no build principal e `7` no de controle, com o SHA-256 do binário carregado e a liberação dos mapeamentos confirmada no host. A AET-020 inspecionou o APK de teste com `aether inspect`, que relata pacote, Activity inicial, DEX e ABIs e rejeita ZIP truncado, duplicado, com caminho inválido ou acima dos limites. A AET-066 executou o Native Probe a partir do APK com `aether probe app.apk`, conferindo que o ELF extraído tem o hash do artefato isolado e registrando a etapa atingida quando o ZIP, a biblioteca ou o ELF são rejeitados. Isso fecha o M00, cujo comportamento passou a ser uma [baseline permanente de regressão](docs/engineering/baseline-m00.md). A AET-006 abriu o M01: na fixture `elf-data`, `.data` traz os valores do arquivo, o BSS de 64 KiB começa zerado e é gravável, e as proteções `r--`, `r-x` e `rw-` foram confirmadas pelo kernel e por faltas do código convidado. Layouts com permissões incompatíveis são rejeitados antes do mapeamento. A AET-004 fixou o Android de referência: Android 15 (API 35) no Android Emulator, num AVD dedicado, com páginas de 16 384 bytes medidas e imagem e fingerprint conferidos. A AET-005 executou 24 casos do M00 e da AET-006 no Aether e nesse Android, com o mesmo SHA-256. Foram 18 equivalentes, 4 diferenças conhecidas (`SIGBUS` no macOS contra `SIGSEGV` no Linux, e o segmento sem leitura que o Aether recusa), 1 divergência aberta (`PT_GNU_STACK` executável, aceito pelo Android) e 1 caso não executado (carga a partir do APK). A AET-007 acrescentou relocações relativas e RELRO. Na fixture `elf-reloc`, o ponteiro relocado menos a base de carga é o addend da relocação, e as páginas do RELRO ficam `rw-` durante a relocação e `r--` depois. Isso foi conferido pelo kernel e por falta de escrita. Relocações fora do recorte, destinos inválidos e RELRO fora de um segmento gravável são rejeitados antes do mapeamento. Na entrega da AET-007, a suíte convencional passou 71 testes sem emulador e a diferencial executou uma bateria de 37 casos: 27 equivalentes, 8 diferenças conhecidas, 1 divergência e 1 não executado. [AET-004](tasks/004-referencia-android-16k.md) · [AET-005](tasks/005-suite-diferencial.md) · [AET-007](tasks/007-relocacao-e-relro.md) · [Suíte diferencial](tests/differential/README.md) · [AET-001](tasks/001-fixture-elf-arm64.md) · [AET-002](tasks/002-execucao-elf-minima.md) · [AET-003](tasks/003-validacao-cli.md) · [AET-065](tasks/065-native-probe-42.md) · [AET-020](tasks/020-inventario-apk.md) · [AET-066](tasks/066-native-probe-apk.md) · [AET-006](tasks/006-segmentos-e-protecoes.md) · [Quadro de tarefas](tasks/README.md) · [Progresso por marco](MARCOS.md)

## Uso

Para reproduzir a verificação convencional no macOS ARM64, rode `tests/verify.sh`. Para incluir as comparações com o Android de referência e a conferência dos hashes da imagem, rode `tests/verify.sh --android`. A AET-010 registra as versões de Rust, Command Line Tools, NDK, build-tools, plataforma Android, JDK e Python usadas na validação. [Ambiente e preparação](tasks/010-toolchain-e-regressao.md)

```sh
tests/fixtures/build-all.sh
cargo build
./target/debug/aether call tests/fixtures/elf-minimal/build/libaether_fixture.so aether_fixture_combine 2 5
./target/debug/aether call tests/fixtures/elf-data/build/libaether_data.so aether_bss_fill 3
./target/debug/aether call tests/fixtures/elf-reloc/build/libaether_reloc.so aether_reloc_offset 0
./target/debug/aether call tests/fixtures/elf-import/build/libaether_import.so aether_import 5
./target/debug/aether probe tests/fixtures/native-probe/build/libprobe.so
./target/debug/aether inspect tests/fixtures/probe-apk/build/probe.apk
./target/debug/aether probe tests/fixtures/probe-apk/build/probe.apk
cargo test
tests/differential/run.sh abi_  # prova da assinatura mista e do callback
tests/differential/run.sh   # opcional: suíte diferencial no Android de referência
python3 tests/differential/host/thread_pointer.py --variantes  # opcional: estratégias de TLS da AET-090
```

`aether call` chama a função como `int64_t f(int64_t...)`, com até dois argumentos. `aether probe` executa o Native Probe, `int32_t aether_probe(void)`, de uma biblioteca ou de `lib/arm64-v8a/libprobe.so` dentro de um APK. Os dois aceitam apenas bibliotecas no recorte do primeiro marco e mostram o SHA-256 do arquivo, os segmentos com a parte zerada (BSS), as relocações aplicadas e o RELRO, as proteções observadas, o retorno e a liberação dos mapeamentos. `aether inspect` lista pacote, Activity inicial, DEX e bibliotecas nativas de um APK sem executar nada. `aether --help` lista os códigos de saída. A suíte diferencial exige o Android SDK com o emulador e a imagem de 16 KiB do Android 15. O [README da suíte](tests/differential/README.md) descreve como preparar o ambiente.

## Documentação

| Para entender | Comece aqui |
| --- | --- |
| Visão, prioridades e evolução do projeto | [Estratégia técnica](docs/foundation/estrategia.md) · [Identidade e versionamento](docs/foundation/identidade.md) |
| O que um app espera do Android | [Pilha Android](docs/foundation/android.md) · [Catálogo de contratos](docs/compatibility/contratos.md) · [Grafo de dependências](docs/compatibility/componentes.md) |
| Como as decisões foram tomadas | [Arquitetura](docs/architecture/arquitetura.md) · [QGK no Aether](docs/architecture/qgk.md) · [ADRs](docs/decisions/decisoes.md) · [Riscos e questões abertas](docs/research/registro.md) |
| O que aprendemos com projetos existentes | [Pesquisa comparativa](docs/research/ecosystem/README.md) · [Viabilidade técnica](docs/research/viabilidade.md) |
| Como vamos medir compatibilidade e desempenho | [Matriz de compatibilidade](docs/compatibility/matriz.md) · [Baseline de regressão do M00](docs/engineering/baseline-m00.md) · [Suíte diferencial](tests/differential/README.md) · [Diagnóstico, testes e benchmarks](docs/engineering/validacao.md) |
| Como o Aether pode se integrar a um fluxo mobile | [Aplicativos e modos de uso](docs/architecture/aplicativos.md) · [Ferramentas Android e Flutter](docs/research/ferramentas-android.md) |

Para propor uma mudança ou investigar uma incompatibilidade, indique o contrato, a revisão e o ambiente de referência. Uma reprodução mínima com o comportamento esperado e o observado ajuda a transformar o relato num caso de teste. [Diretrizes de engenharia](docs/engineering/engenharia.md) · [Orientações do repositório](AGENTS.md)
