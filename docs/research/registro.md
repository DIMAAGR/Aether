# Registro de riscos e questões abertas

Os riscos abaixo descrevem hipóteses de falha ou incerteza. A prioridade reflete a ordem em que podem bloquear os marcos, sem estimar probabilidade antes de executar provas. Os estados descrevem a evidência disponível nesta fase documental.

## Riscos

| ID | Contrato | Risco e impacto | Como reduzir ou medir | Estado |
| --- | --- | --- | --- | --- |
| R01 | BIN, LNX | ABI, TLS ou sinais corrompem contexto do host ou do app, mesmo quando um ELF simples roda. | Casos de pilha, identidade em duas threads, callback e retomada após sinal. | Diferenças confirmadas em fonte. Observado por teste diferencial: acessos contra a proteção geram `SIGBUS` no macOS e `SIGSEGV` com `SEGV_ACCERR` no Android 15 de referência ([AET-005](../../tasks/005-suite-diferencial.md)). A tradução depende do tratamento de sinais do convidado (M02). |
| R02 | LNX, BIN | Syscalls diretas ou permissões incompatíveis de memória impedem binários upstream de rodar com fidelidade. | Medir chamadas por símbolo e diretas em casos próprios, validar proteções efetivas e falhar de forma explícita fora do recorte. | Caminho geral em aberto. Proteções efetivas de dados, BSS, código e leitura verificadas em fixture própria ([AET-006](../../tasks/006-segmentos-e-protecoes.md)). |
| R03 | RUN, LNX | JIT, GC ou mapeamento em endereço baixo exigem mecanismos indisponíveis na configuração distribuída. | Rodar uma classe interpretada primeiro. Separar os testes de sinais, GC e publicação de código. Testar assinatura e entitlements com proteções normais. | Dependente de prova. |
| R04 | RUN, FWK, ENV | Mistura de revisões ou dependências tardias rompe ABI, classes, imagem de boot ou inicialização. | Fixar artefatos coerentes, registrar hashes e inventariar os caminhos efetivamente acessados. | Grafo estático inicial. |
| R05 | FWK, SVC, ENV | Uma Activity traz dependências transitivas que crescem além do serviço escolhido. | Rastrear o caso mínimo e adicionar uma fronteira por vez. | Dependente da fixture. |
| R06 | SVC, SEC | Identidade reportada ao Android diverge da autorização efetiva, ou uma sessão acessa recursos de outra. | Validar IPC com dois processos, negações do host, descritores herdados e limpeza após falha. | Sem garantia para APKs de terceiros. |
| R07 | HW | Compatibilidade GLES ou Vulkan isolada deixa lacunas de buffers, sincronização, foco ou entrada. | Provar janela 2D antes de GPU e medir upload, apresentação e posse de buffers em separado. | Dependente da prova gráfica. |
| R08 | ENV, SEC | Compartilhamento, cache ou serviços ociosos podem reter dados, crescer sem limite ou conflitar com o isolamento entre sessões. | Começar com composição explícita. Medir duas sessões, inicialização concorrente e regressões de startup, memória e limpeza. | Otimizações em hipótese. |
| R09 | ENV, SEC | Transporte de desenvolvimento e encaminhamento podem dar a uma sessão acesso a outra ou prolongar permissões após a saída. | Validar autorização opt-in, escopo por app, negações e revogação após término e crash. | Dependente da prova ADB. |
| R10 | BIN, RUN, FWK | Uma heurística de inspeção ou um caso bem-sucedido pode superestimar a cobertura de compatibilidade. | Distinguir evidência estática, comportamento observado e caminhos indeterminados no diagnóstico e na matriz. | Critérios documentados. |
| R11 | BIN, RUN, FWK | Retorno fixo, stub ou saída de interface pode parecer execução sem provar o contrato do artefato. | Variar o retorno do Native Probe em um build de controle, conferir o hash carregado e comparar eventos e estado do app nos Probes seguintes. | Mitigado para o ELF isolado: o build de controle devolve `7` pelo mesmo caminho e o runner relata o hash dos bytes executados ([AET-065](../../tasks/065-native-probe-42.md)). Probes seguintes planejados. [Aether Probe](../engineering/aether-probe.md) |

A AET-008 reduziu o risco R11 para a primeira importação com dois argumentos de controle, hashes das duas bibliotecas e uma mutação do nome importado. A [AET-009](../../tasks/009-abi-arm64.md) mediu os slots estreitos da pilha, o retorno e x19 na volta de um callback síncrono. Permanecem abertos em R01 os contratos de TLS, x18 e contexto de sinais nas AET-014 e AET-017. [Resultados](../../tasks/008-importacao-elf.md)

R01 e Q02 têm agora um ponto de reprodução no linker original. O primeiro contrato pendente é instalar o ponteiro de thread em `TPIDR_EL0`. No Mac a medição termina antes da escrita. A AET-014 deve testar a independência do TLS e o retorno ao contexto do host. As diferenças de sinais seguem na AET-017. [Evidência da AET-012](../../tasks/012-bionic-e-linker.md)

## Questões abertas

| ID | Questão | Evidência que permite decidir |
| --- | --- | --- |
| Q01 | Quais assinaturas, relocações e regras de namespace aparecem na primeira dependência do ELF mínimo? | Inventário de ELF e comparação da resolução e dos erros com a referência. Sem dependência, o NDK r28c para a API 35 emite `R_AARCH64_RELATIVE` em `DT_RELA` com `BIND_NOW`, e o lld põe o RELRO num `PT_LOAD` próprio. Um ponteiro para função exportada já gera `R_AARCH64_ABS64` ([AET-007](../../tasks/007-relocacao-e-relro.md)). |
| Q02 | Qual fronteira consegue mediar syscalls e preservar TLS de Bionic no macOS com as proteções normais? | Provas comparáveis de importação, instrução direta, threads, interrupção e retorno. |
| Q03 | O caminho de ART interpretado consegue inicializar com quais classes, imagem, GC e funções de APEX? | Execução da mesma classe e inventário de dependências e acessos observados. |
| Q04 | Que assinatura, entitlement e versão do macOS seriam necessários para o runner real? | Provas distintas de mapeamento ELF, sandbox, `x18` se necessário e JIT se exigido. Na [AET-002](../../tasks/002-execucao-elf-minima.md), um binário com assinatura ad-hoc do linker, sem hardened runtime, mapeou código ELF com a sequência `RW` → `RX` em memória anônima, sem `MAP_JIT`, no macOS 27.0. Hardened runtime e o perfil distribuído continuam sem prova. |
| Q05 | Quais APIs de framework e contratos de serviços o primeiro APK exige, e qual política de `SDK_INT` e recursos representa esse recorte? | Traço de ciclo de vida, matriz de APIs chamadas e casos de divergência por target SDK. |
| Q06 | Quais casos de layouts exclusivos de 4 KiB justificariam suporte futuro? | APK-alvo que precise do suporte e evidência de que proteções e memória são representáveis no host escolhido. O Android 15 de 16 KiB de referência também falha ao carregar a fixture de 4 KiB por `dlopen` ([AET-005](../../tasks/005-suite-diferencial.md)). |
| Q07 | A primeira janela precisa de um compositor Android reaproveitado, ou basta um contrato estreito de superfícies? | Prova de conteúdo, sincronização de buffer e entrada com uma Activity controlada. |
| Q08 | Qual subconjunto permite usar ADB e Flutter Tools com um APK em debug e sem ampliar as permissões do runner? | Prova de descoberta, lançamento, logs, hot reload e encerramento com autorizações e versão das ferramentas registradas. |
| Q09 | Quais serviços realmente pesam em startup e memória, e qual métrica é adequada no Mac? | Linha de base por sessão, intervalo ocioso e caminhos com ou sem serviços extras, com método de atribuição publicado. |
| Q10 | Resolvida no host de referência. `PT_GNU_STACK` com PF_X é admitido com pilha efetiva `rw-`. O segmento de texto exclusivamente executável permanece fora do perfil deste backend. | Pedido ELF `--x`, consulta Mach `r-x` após PROT_EXEC e leitura efetiva do byte 42. [Experimentos e critérios de revisão](../engineering/consolidacao-pre-aet-008.md) |

Ao obter nova evidência, atualizar a [matriz](../compatibility/matriz.md), a aresta do [grafo](../compatibility/componentes.md) e o ADR correspondente quando a decisão mudar.

R01 · O controle Darwin perde TPIDR_EL0 após a suspensão. A célula do backend preservou os dois valores. ShadowCallStack e retomada assíncrona dentro da ponte seguem abertos. [AET-014](../../tasks/014-tls-e-registros.md)
