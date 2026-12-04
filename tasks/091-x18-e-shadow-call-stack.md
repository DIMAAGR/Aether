# AET-091 — Preservar x18 e ShadowCallStack do convidado

**Estado** — Concluída pelo gate de recusa SCS do M02. Os acessos explícitos do Bionic fixado usam x18 lógico por thread.
**Dependências** — [AET-014](014-tls-e-registros.md). Coordena com [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md), [AET-037](037-perfil-runner-macos.md) e a ponte de syscalls em desenvolvimento.

**Risco** — [R12](../docs/research/registro.md#riscos). **Decisão relacionada** — [ADR 011](../docs/decisions/decisoes.md#adr-011--ponteiro-de-thread-android-no-backend-macos).

O gate pode ser provado com a fixture própria e o linker fixado. A [AET-012](012-bionic-e-linker.md) consome o gate para fechar o bootstrap.

## Entrega

Preservar o valor de x18 do convidado em execução direta, suspensão, retomada, concorrência, callbacks, sinais e transições entre host e convidado, ou recusar com diagnóstico explícito o código que dependa dele. Esta é uma tarefa de fidelidade funcional e de segurança da execução. Ela foi separada da [AET-090](090-otimizacao-tls.md), que trata apenas do desempenho do TLS.

O modo `custom-x18-abi` do macOS é avaliado aqui somente como mecanismo de preservação do x18 original do convidado. Ele nunca armazena o TLS do Aether nem dados do host.

## Fatos medidos

Medições de 2026-12-04 no Mac M3, macOS 27.0 (26A428), SIP ativo e sem `boot-args`. Referência Android: emulador `sdk_gphone16k_arm64`, Android 15, `AE3A.240806.043`. Toolchain: NDK r28c (clang 19.0.1).

| Fato | Evidência | Tipo |
| --- | --- | --- |
| Nenhum ELF da imagem de referência usa ShadowCallStack. | 723 ELF de `/system/lib64` e `/system/bin`, mais libc, libm e libdl da APEX runtime: zero ocorrências de `str x30, [x18], #8` e de `ldr x30, [x18, #-8]!`. | Inspeção |
| Bionic escreve e manipula x18 mesmo sem instrumentação. | libc (`1c793885…35b3c5`): `__init_additional_stacks` faz `mov x18, x19` em 0x6b970. `sigsetjmp` guarda os bits baixos em 0x8113c, e `siglongjmp` recompõe x18 em 0x81444–0x81448. A libunwind salva e restaura x18 em 0xcafa0 e 0xcaf08. O linker auditado faz o mesmo em 0x9fe54 e 0xf0bb4. | Inspeção |
| Um app pode trazer código SCS próprio. | O NDK r28c emite o par SCS com `-fsanitize=shadow-call-stack`. O executável e a biblioteca de controle rodam no Android de referência com status 0. | Execução no Android |
| O Aether atual não preserva x18 para código SCS. | Biblioteca própria com `aether_probe` SCS: o Android devolve `42` com e sem SCS. No Aether (`aether probe`, HEAD `ea5ff80`), o build SCS é encerrado por `SIGSEGV` na primeira instrução, `str x30, [x18], #8`. O controle sem SCS devolve `42`. | Comparação exploratória |
| Sem o modo customizado, o macOS não preserva o x18 da aplicação. | No controle, x18 é zerado após uma suspensão longa. Com o modo ativo e o entitlement, o valor sobrevive à mesma suspensão. | Execução no host |
| O modo exige o entitlement `com.apple.security.custom-x18-abi-toggle`. | Sem o entitlement, o processo é encerrado com status 133. Com assinatura ad-hoc, SIP ativo e o entitlement, a troca funciona. Um par de trocas custa 4,7 ns. | Execução no host |
| O contrato público vem de `<os/arch/arm64.h>`, disponível a partir de `macos(26.4)`. | Com o modo ativo, a thread não pode chamar bibliotecas ou frameworks do macOS, inclusive POSIX e callbacks. As exceções são as duas funções do modo. Trocar para o estado atual aborta o processo. Desligar o modo destrói o x18 customizado, que a aplicação deve salvar e restaurar. O sistema cuida do x18 do lado macOS. Handlers de sinal devem envolver chamadas ao sistema com o par de trocas, ou os sinais devem ser mascarados. O header não menciona entitlement. | Fonte |

Os artefatos exploratórios estão fora do repositório: `probe_scs.c` (`4dde9da4…`), o build SCS (`9e038e22…`) e o de controle (`b9936c10…`). A versão permanente entra como fixture própria da suíte diferencial.

## Gate do bootstrap Bionic

| Código convidado | Efeito sem preservação | Classificação |
| --- | --- | --- |
| Linker e libc da referência (sem SCS) | O x18 que o Bionic instala se perde ao cruzar o host, e `siglongjmp` recompõe um valor inválido. Nada observado desreferencia esse valor. | Diferença registrada. Não bloqueia a fixture atual. |
| Biblioteca ou executável com SCS | Falta na primeira gravação na pilha sombra. Se o x18 sobreviver por acaso até uma preempção, a falha passa a depender do escalonamento. | Bloqueia a declaração de suporte. |
| Retomada com x18 não nulo vindo de outro contexto | A pilha sombra apontaria para memória errada, com corrupção silenciosa. | Risco de segurança a excluir por prova. |

Antes de declarar o bootstrap Bionic completo ou o suporte a código nativo de terceiros, uma de duas condições deve valer:

1. A preservação do x18 do convidado passa na prova diferencial abaixo.
2. O Aether recusa, com diagnóstico explícito, o código em que a inspeção detectar instruções SCS. Isso não conta como suporte. A inspeção é uma heurística ([R10](../docs/research/registro.md#riscos)): ela não substitui a prova de execução nem garante a ausência de outros usos de x18.

A AET-090 continua fora do caminho crítico. Esta tarefa pode bloquear o bootstrap.

## Prova diferencial

Fixture própria `elf-scs`, construída com o NDK fixado e `-fsanitize=shadow-call-stack`, com um build de controle sem SCS. Cada caso roda no Aether e no Android de referência com o mesmo SHA-256.

| Caso | Exercita | Esperado no Android |
| --- | --- | --- |
| Cadeia aninhada | Profundidade N de chamadas SCS, retorno e valor de x18 ao sair | Valor de retorno e x18 restaurado |
| Suspensão e retomada | Laço SCS longo, com preempção forçada e `sleep` em outra thread | Retorno correto após a preempção |
| Concorrência | Duas ou mais threads SCS, cada uma com x18 distinto | Sem cruzamento de pilhas sombra |
| Callback | Função SCS → import resolvido pelo Aether → callback SCS do convidado | Retornos corretos nos dois níveis |
| Ponte de TLS | Leitura e escrita de TPIDR_EL0 no meio de uma cadeia SCS | x18 e TLS inalterados |
| Ponte de syscall | `svc` no meio de uma cadeia SCS, pela ponte Linux | x18 inalterado e retorno da syscall |
| `setjmp` e `longjmp` | `sigsetjmp`/`siglongjmp` da libc original | x18 recomposto válido |
| Sinal | Handler SCS do convidado, com entrega dentro e fora das pontes | Depende da [AET-017](017-sinais-e-contexto.md) |
| Controle negativo | Mesmo código SCS sem preservação | Falha determinística no Aether, registrada como diferença até a correção |

Inspeção, execução e comparação ficam registradas como evidências distintas. Um caso não executado não conta como aprovado. A fixture não é alterada para esconder divergência.

## Mecanismo avaliado: `custom-x18-abi`

O modo só preserva o x18 do convidado entre as trocas. Ele não substitui a ADR 011, e o TLS do Aether não usa x18. Com o modo ativo, nenhum código do host pode chamar o Darwin. Por isso, cada ponte que alcança Rust, libc ou dyld precisa:

1. salvar o x18 do convidado no quadro da ponte;
2. desligar o modo;
3. executar o código do host;
4. religar o modo;
5. restaurar o x18 do convidado.

A estratégia de TLS em produção, a `tlv` da AET-090, chama `_tlv_get_addr` direto do stub. Essa função pertence ao dyld e seria proibida com o modo ativo. A variante A da AET-090, com `pthread_getspecific`, também é uma chamada de biblioteca. Com o modo ativo, toda ponte que chama o Darwin soma um par de trocas, cerca de 4,7 ns no M3.

### Estrutura no QGK

| Etapa | Responsabilidade |
| --- | --- |
| Gate In | Exigir macOS 26.4+ (símbolo com ligação fraca e verificação de disponibilidade) e verificar o entitlement do próprio processo antes da primeira troca, porque a troca sem ele encerra o processo. Combinar com o inventário ELF: instruções SCS e escritas em x18. |
| Couple | Por thread, ao entrar no convidado: definir a política de sinais, ligar o modo e carregar o x18 do convidado a partir do contexto da thread. |
| Execute | ARM64 direto. Nenhuma troca nem chamada ao Darwin enquanto o convidado executa. |
| Pontes | Fazer as trocas somente nas fronteiras que alcançam o Darwin. Operações atendidas sem o Darwin ficam com o modo ativo, sem trocas. |
| Gate Out | Ao sair do convidado ou encerrar a thread: salvar o x18 final, desligar o modo, liberar a pilha sombra conforme o contrato Bionic e invalidar o contexto. |

A amortização vem de concentrar as trocas em acoplamento, desacoplamento e nas pontes que realmente chamam o Darwin. A estratégia é escolhida antes da publicação dos stubs RX, sem verificação do modo no caminho quente.

**Questão aberta.** O acesso por thread ao TLS do Aether com o modo ativo, sem chamar o Darwin e sem ABI privada, não tem mecanismo identificado. Sem ele, cada acesso de TLS custa o quadro completo e um par de trocas: 12.5 ns, contra 1.65 ns da `tlv` em modo normal ([medição da AET-090](090-otimizacao-tls.md#troca-de-abi-x18-coordenação-com-a-aet-091)). O Gate In confere o entitlement com `SecTask` antes da primeira troca: sem ele, a troca parece funcionar e, com os sinais bloqueados, a seguinte fica presa num `brk`.

### Sinais

Os handlers do Aether verificam `os_custom_x18_abi_enabled()` e envolvem as chamadas ao sistema com o par de trocas, ou os sinais ficam mascarados durante o modo. A entrega dentro de uma ponte, com o modo desligado, precisa de um caso próprio. A semântica Android dos sinais permanece na AET-017.

## Coordenação com a ponte de syscalls

A ponte `_aether_linux_svc_bridge`, ainda não commitada no momento desta tarefa, reutiliza o quadro de 688 bytes da ponte de TLS e chama `_aether_linux_svc` em Rust. Ela é uma fronteira para o Darwin, como a ponte de TLS, e as duas precisam do mesmo tratamento:

- O quadro salva x0–x15 e x17, e x16 é salvo pelo stub. O x18 do convidado não é salvo, porque hoje não pode ser preservado.
- A troca de ABI não é obrigatória em todas as pontes. Os caminhos locais, inteiramente controlados pelo Aether e sem chamadas ao Darwin, ficam com o modo ativo e sem troca. Só os caminhos que cruzam de fato a fronteira host/convidado salvam x18 e fazem o par de trocas.
- Essa variante é escolhida por ponte antes da publicação RX, como parâmetro da macro `aether_bridge`, e não por teste no caminho quente. A sequência de salvamento e troca fica escrita uma única vez na macro.
- Esta tarefa não altera os arquivos da ponte. A mudança entra depois que o trabalho da ponte de syscalls estiver integrado.

## Assinatura, distribuição e versões

| Perfil | Situação |
| --- | --- |
| Ad-hoc local, SIP ativo | Funciona com o entitlement. Verificado. |
| Developer ID com hardened runtime e notarização | Não verificado. O Hadron afirma que o entitlement é irrestrito, sem prova local. |
| Mac App Store | Não verificado. Fora do recorte atual. |
| macOS anterior a 26.4 | Sem mecanismo público. O caminho previsto é recusar o código SCS detectado e registrar a perda de x18 como diferença conhecida. |
| Versão mínima | O header declara 26.4. O MR 12716 do Wine cita 26.5 para o próprio conjunto de recursos. A divergência fica aberta até um teste em 26.4. |

Pelo princípio de mínimo privilégio, o entitlement pertence apenas ao processo runner que executa o convidado ([AET-037](037-perfil-runner-macos.md)). A CLI, o instalador e os launchers não o recebem. Os modos Developer e Automation não desligam a verificação do entitlement nem o gate SCS.

## Restrições

- Sem ABI privada do Darwin no runtime de produção. Por exemplo, o Mac.apk liga o bit 48 de TPIDR_EL0 diretamente, o que não é admitido.
- Não reservar x18 para dados do Aether.
- Preservar W^X, o isolamento por thread, o ciclo de vida e a [baseline do M00](../docs/engineering/baseline-m00.md).
- Não desenvolver em paralelo com a AET-090 mudanças que alterem o quadro da ponte sem coordenar as duas.

## Critérios de conclusão

- A fixture `elf-scs` e o controle estão versionados, com build reproduzível e SHA-256 registrados.
- Os casos diferenciais executam no Android e no Aether. As divergências restantes estão classificadas, e nenhum caso não executado conta como aprovado.
- O gate do bootstrap está implementado: preservação comprovada ou recusa com diagnóstico para código SCS.
- Se o modo for adotado: a política de sinais está testada, o custo por ponte foi medido e o entitlement está restrito ao runner. O comportamento em versões sem suporte está demonstrado.
- O perfil de assinatura distribuído foi testado ou está registrado como pendente no R12 e na Q04.
- A matriz, o grafo, o R12, a ADR 011 e o README estão atualizados, e a baseline do M00 foi verificada.

## Resultado parcial do gate

O NDK r28c emite dois pares de gravação e recuperação de LR via x18 na cadeia aninhada. A admissão detecta as palavras ARM64 auditadas em PT_LOAD executáveis e rejeita a imagem antes do mapeamento. O Android retorna 21 com o ELF instrumentado. O controle sem SCS retorna 21 em ambos. Os hashes dos dois ELF são conferidos no build e na suíte. A recusa é uma diferença conhecida e não entra no escopo suportado. Preservação de x18 nas pontes, sinais, concorrência e demais casos SCS seguem em aberto. [Fixture](../tests/fixtures/elf-scs)

[Relatório diferencial do M02](../tests/differential/resultados/m02-contratos-android15-16k.json)

## Resultado do M02

O linker e a libc pinados usam oito operações explícitas de x18 adaptadas durante a carga. Os stubs preservam o x18 físico Darwin e operam sobre a célula convidada. O teste local executa as instruções adaptadas em duas threads simultâneas e verifica o valor restaurado, acesso à célula de cada thread, zeragem e RX efetivo. O bootstrap executa com a estratégia TLV selecionada e sem modo `custom-x18-abi`. O entitlement continua reservado à alternativa experimental documentada. [Diferencial M02](../tests/differential/resultados/m02-bootstrap-android15-16k.json)

O gate adota a segunda condição, com rejeição prévia da sequência SCS da fixture. O diferencial mediu retorno 21 no controle nos dois ambientes e a recusa com diagnóstico no Aether para o ELF instrumentado, que devolve 21 no Android. Casos que exigem executar a pilha sombra continuam fora do escopo suportado. A distribuição e a cobertura da heurística seguem no R12 e na Q04. [ADR 013](../docs/decisions/decisoes.md#adr-013--x18-auditado-e-sinais-no-processo-de-prova)
