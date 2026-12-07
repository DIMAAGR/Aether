# AET-111 — Isolar a projeção Darwin e o dono da reserva

**Estado** — Em andamento. A extração das ações preserva o acesso direto a x18 nos dois releases quando a máscara por thread permanece na fachada Linux. [Subpasso e evidências](#restauração-do-x18-após-o-handler-convidado)

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-105](105-pilares-fisicos.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 8

Após 1, 2b e 6a. 8a. `platforms/macos/memory/{reservation,protection}`, com `release/Drop` juntos. 8b. Separar `alt_stack/actions/code_ranges/frame` do Linux em passos próprios. 8c. Projetar os campos de `ucontext_t` em `platforms/macos/signals/context`.

## Critérios de conclusão e validação

A–F no perfil atingido. Nas falhas de load/unmap, confirmar dono e liberação única. No sinal, conferir máscaras, altstack, GPR, FP/SIMD, x18 e retomada. Preservar sincronização/atomics da inscrição e ausência de heap ou lock adicional no handler. Reverter VM, grupos de sinal e projeção nativa separadamente.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Separar reserva, proteção, pilha alternativa, ações e projeção de contexto.

## Bloqueio do primeiro subpasso

A revisão de controle é `da164c5`, conclusão da AET-110. O candidato `818c8fa` move a reserva com `release`, `unmap`, `Drop` e seus testes para `memory/reservation.rs`. A branch local `investigacao/aet-111-abi-reserva` conserva esse candidato. Na ocasião do primeiro bloqueio, a implementação da reserva na `main` permanecia em `da164c5`.

O verificador versionado compara o número de instruções, a desmontagem normalizada e os destinos de chamadas de cada um dos cinco quadros. Em release convencional, os cinco coincidem. No perfil experimental, quatro coincidem e o último, `_aether_linux_leave_thread`, tem 31 linhas no relatório. O valor de referência é 16. O comando documentado retornou 1 tanto na compilação inicial quanto na reconstrução com diretório Cargo vazio. [Critério da AET-104](104-contratos-origem-worker.md) · [Referência](evidencias/104-quadros-arm64.tsv) · [Execuções e status](evidencias/111-validacoes.tsv)

| Artefato observado | Instruções até o retorno | Bytes entre o retorno e o próximo símbolo | Gate oficial |
| --- | ---: | ---: | --- |
| Release JIT de controle | 16 | 0 | Aprovado |
| Release convencional do candidato | 16 | 0 | Aprovado |
| Objeto ARM64 do candidato JIT, antes do link | 16 | 0 | Inspeção do objeto |
| Release JIT do candidato, nas duas compilações | 16 | 60 | Reprovado |

O objeto contém o quadro no intervalo `[0x608, 0x648)`, termina em `ret` a `0x644` e o próximo símbolo começa em `0x648`. No primeiro executável JIT do candidato, o quadro começa em `0x1000539c8`, o retorno fica em `0x100053a04` e o símbolo seguinte começa em `0x100053a44`. As quinze palavras entre eles são zeros. O desassemblador as mostra como `udf #0`. O coletor atribui todas as linhas até o próximo rótulo ao quadro. A desmontagem do objeto e os bytes do executável localizam a diferença após a restauração da pilha hospedeira e seu retorno.

O SHA-256 dos 64 bytes executados até `ret` é `388e58e78564a15b970136528f14f6a63be7f85ba80184f04894f04605a1b849` nos três drivers inspecionados e na reconstrução. O digest histórico da **desmontagem normalizada** é `1e1a5069c160a654be1a24c41510ae671328db8b5999755cbe6806631c2cab0a`. O coletor produziu `ba0ecf8f8fbdcf6d6a59e97226987ab419dd0ad89642c6dc68342d71154e5fd7` ao incluir o preenchimento. Os cinco destinos C-ABI e os 20 símbolos preservaram ligação e identidade.

**Verificações independentes.** Passaram a formatação, os dois Clippy, a compilação com todas as features, a M00 e os inventários de 134 e 140 testes. As 62 páginas públicas por perfil mantiveram suas 491 declarações. A reserva conservou as fixtures e as referências versionadas. A comparação do handler de sinais manteve as contagens de chamada indireta e de cópia. A transferência Bionic e a entrada cooperativa passaram nos dois perfis. Os resultados do gate JIT continuam registrados como falhas. O avanço ficou suspenso até a correção do delimitador.

**Condição de retomada.** Validar separadamente um método que determine a extensão do quadro por uma fonte independente do código esperado, confira cada instrução e cada destino no executável ligado e identifique qualquer preenchimento entre símbolos. Conservar as cinco contagens e os cinco digests da AET-104. Uma regra que simplesmente descarta tudo após o primeiro `ret` poderia ocultar outro bloco de código. A pendência diz respeito à leitura do Mach-O e é independente da proteção MAP_JIT acompanhada na AET-117.

**Retomada autorizada.** O gate corrigido identificou os 60 bytes de preenchimento e aprovou os cinco quadros originais. Os status 1 do primeiro verificador continuam no registro histórico. [Correção, critérios e execuções](104-contratos-origem-worker.md#delimitação-dos-quadros-no-mach-o)

## Subpassos integrados

| Commit local | Escopo | Verificação |
| --- | --- | --- |
| `94611ff` | Delimitação do verificador da AET-104 | Sete testes, oito drivers preservados, os 20 símbolos e as cinco assinaturas. No segundo build JIT de `818c8fa`, o objeto da rlib também confirmou o preenchimento. |
| `b4179c9` | Reserva Darwin, liberação e destrutor | Conteúdo de `818c8fa` retomado. M00, as duas ABIs e testes de liberação explícita, em falha e no Drop passaram. |
| `90b868d` | Proteções solicitadas e observadas, geometria de página | M00, inventários, API, os cinco quadros e comparação do handler passaram nos dois perfis. |
| `7c0e589` | Pilha alternativa e pinagem por thread | A primeira extração deslocou duas consultas da pilha para uma função auxiliar. Com o acesso ao intervalo marcado para inlining, as contagens do handler coincidiram nos dois perfis. M00 aprovada. |

As verificações por subpasso mantiveram 134 testes convencionais, 140 experimentais e 491 declarações em 62 páginas públicas por perfil. [Execuções e ocorrências desde o primeiro candidato](evidencias/111-validacoes.tsv)

## Restauração do x18 após o handler convidado

A branch local `investigacao/aet-111-acoes-x18` preserva o candidato `269efce`. Seu único delta de produção em relação ao controle imediato `7c0e589` é a extração das ações e máscaras para `signals/actions.rs` e a composição correspondente na fachada Linux. As operações Rust que restauram x18 continuam as mesmas. A compilação release produziu um caminho de chamadas diferente no perfil experimental.

| Artefato | Restauração da célula lógica após a volta do convidado | Chamadas indiretas nesse acesso |
| --- | --- | ---: |
| Controle convencional e JIT | Chamada direta ao acessor de `x18::VALUE`, seguida da gravação. O acessor chama o thunk TLV Darwin. | 1 |
| Candidato convencional | Mesmo caminho do controle. | 1 |
| Candidato JIT, build original e build limpo | `LocalKey::initialize_with` carrega o ponteiro do acessor e o chama com `blr`. O acessor chama o thunk TLV Darwin. | 2 |

No primeiro executável JIT do candidato, o endereço em `__DATA_CONST,__const` a `0x1000f68f0` contém `0x1000552e4`. O símbolo nesse endereço é o acessor de `x18::VALUE`. A desmontagem mostra a chamada indireta desse acessor em `initialize_with` e a chamada TLV existente dentro do acessor. Essa conferência distingue a restauração de x18 das duas atualizações da máscara de sinais, que também usam `LocalKey`. O segundo build usou um diretório Cargo vazio e reproduziu o caminho. Para inspecionar, usar `xcrun llvm-objdump --macho --disassemble` no driver release e resolver o endereço do acessor com `xcrun otool -s __DATA_CONST __const` e `xcrun nm -n`. [Trechos dos drivers, endereços e identidades](evidencias/111-restauracao-x18.txt)

**Resultado funcional.** O candidato passou na M00, nos dois Clippy, na API, nos inventários e nos cinco quadros da AET-104. Os 72 casos e os 11 controles de segurança mantiveram os resultados em ambos os perfis da referência Android, inclusive retorno zero e classificação equivalente em `signal_context`. O bootstrap Bionic, o ensaio TLS e a AET-042 passaram. A regressão confirmada é uma indireção adicional no caminho de restauração. O seu custo em nanossegundos permanece sem medição.

**Retomada.** O ponto de partida na `main` é a pilha alternativa validada. Uma nova extração de ações e máscaras precisa preservar a chamada direta ao acessor, comprovar a sequência até o thunk TLV nos dois perfis e repetir os gates do subpasso. A investigação da AET-117 continua independente. A projeção de contexto, o fechamento da AET-111, as tarefas 112–114 e a bateria final seguem pendentes.

## Extração das ações preservando o acesso a x18

No controle `7c0e589`, o compilador especializou a escrita no corpo de `deliver`. A chamada direta ao acessor monomorfizado de `x18::VALUE` devolve em x0 o endereço da célula. A instrução seguinte grava o x18 lógico nesse endereço. O acessor usa o descritor de `VALUE` na seção Mach-O `__DATA,__thread_vars` e invoca seu thunk uma vez. Em `269efce` experimental a especialização da operação de escrita ficou fora do chamador. A implementação compartilhada de `LocalKey<Cell<u64>>::initialize_with` recebe a chave por endereço e chama o ponteiro nela armazenado. O alvo concreto é o mesmo acessor. As consultas de máscara chegam a outro símbolo. Essa distinção foi conferida no executável ligado. As emissões auxiliares de LLVM IR para a biblioteca isolada geraram outra forma de código e não permitem atribuir a decisão a um limiar específico de custo do LLVM.

| Variação local sobre a extração | Observação nos executáveis |
| --- | --- |
| `#[inline]` em `x18::write` | A escrita usa a indireção adicional nos dois perfis. |
| `VALUE.with` na escrita | O compilador reutilizou o endereço da célula obtido antes da chamada ao convidado. |
| Somente a declaração de `MASK` na fachada | Recupera a chamada direta apenas no convencional. |
| `#[inline(never)]` em `x18::write` | A chamada direta à escrita resolve o descritor com um thunk. A contagem local de chamadas indiretas em `deliver` muda no experimental, na leitura anterior ao callback. |
| Declaração **e operações** da máscara na fachada, acessor x18 original | Chamada direta ao acessor de `VALUE`, um thunk e gravação imediata nos dois perfis. As contagens de cópias e chamadas indiretas em `deliver` coincidem com as do controle. |

A divisão escolhida mantém em `actions.rs` a tabela atômica, as disposições, a tradução do número de sinal, a espera e a entrega por TID. A fachada possui a célula da máscara, a herança, a tradução dos bits e `sigprocmask`. O acesso a x18 conserva o corpo Rust, a visibilidade e os atributos do controle. No convencional, o descritor resolvido foi `0x1000fd108` e no experimental `0x1000fd110`. O teste local confere o símbolo em cada executável, pois o endereço pode variar entre links. [Desmontagem dos dois perfis](evidencias/111-x18-acoes.txt)
