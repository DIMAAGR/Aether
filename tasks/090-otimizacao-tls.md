# AET-090 — Otimizar o hot path de TLS do convidado

**Estado** — Bloqueada. Oito dos nove critérios foram atendidos e a estratégia `tlv` está em produção. Falta contar as execuções dos sítios TLS no bootstrap depois da primeira syscall, o que depende da ponte de syscalls da [AET-012](012-bionic-e-linker.md).  
**Dependências** — [AET-014](014-tls-e-registros.md), [AET-012](012-bionic-e-linker.md) (só para a contagem pendente).

Tarefa técnica de desempenho. Nenhuma tarefa depende dela e ela não entra no caminho crítico do bootstrap Bionic ([AET-012](012-bionic-e-linker.md)), que continua sobre a ponte atual. A pesquisa está fechada e os experimentos seguem a [ordem abaixo](#ordem-dos-experimentos). Execute-a em paralelo, sem refatorar o resto do backend. A preservação de x18 e da ShadowCallStack é fidelidade e segurança, não desempenho, e fica na [AET-091](091-x18-e-shadow-call-stack.md).

## Entrega

Medir alternativas à ponte TLS da [ADR 011](../docs/decisions/decisoes.md#adr-011--ponteiro-de-thread-android-no-backend-macos). A ponte atual só é substituída por uma alternativa que comprove equivalência funcional e ganho mensurável.

## Baseline

A implementação atual é a baseline funcional. Ela continua padrão até a decisão desta tarefa e fica selecionável no harness como variante de referência.

Cada `mrs`/`msr` de `TPIDR_EL0` auditado desvia para um stub de 40 bytes (`thread_pointer/mod.rs`). O stub salva x16 e LR e chama `aether_tls_slot_bridge` (`slot.S`). A ponte:

- monta um quadro de 688 bytes;
- salva x0–x15, x17, NZCV, FPSR, FPCR e Q0–Q31 inteiros;
- chama `aether_current_tls_cell`, um acessor Rust de `thread_local!`;
- restaura tudo e devolve a célula em x16.

O stub então executa o `ldr` ou `str` convidado e volta à instrução seguinte.

O linker auditado (SHA-256 `3f3047ad…9790`) tem 663 sítios `mrs Xd, TPIDR_EL0` e um único `msr TPIDR_EL0, Xs`. Os destinos dos `mrs` são quase todos registradores preservados pelo callee: x21 (120 sítios), x19 (103), x23 (75), x20 e x22 (74 cada) e x24 (70). Esses são os sítios estáticos. A tarefa também mede quantas vezes cada um executa no bootstrap.

Os números de referência abaixo são do M3, em release, com mediana de sete amostras. Eles vêm de `tests/differential/tls_window.rs` ([AET-014](014-tls-e-registros.md#custo-no-m3)).

| Operação | Original | Adaptada |
| --- | ---: | ---: |
| Leitura isolada | 0.32 ns | 14.27 ns |
| Par leitura e escrita | 0.32 ns | 28.14 ns |
| Janela com callback | 2.90 ns | 132.60 ns |
| Carga do linker | 0.21 ms | 1.45 ms |

Esse benchmark mede o throughput de uma janela sintética. Ele não é a latência de uma aplicação real.

## Resultados

Medido em 04/12/2026 no Apple M3, macOS 27.0, build release com a feature `tls-variants`. Cada valor é a mediana de 8 rodadas, depois de uma de aquecimento, com as estratégias em ordem rotativa e original e adaptada alternadas. Todas as cinco estratégias reproduziram o resultado do Android de referência na janela de duas threads, e a janela adaptada não teve divergência. As amostras brutas, o ambiente e o bench x18 estão em [evidencias/090-tls-amostras.tsv](evidencias/090-tls-amostras.tsv). Comando: `python3 tests/differential/host/thread_pointer.py --variantes --rodadas 9`.

| ns por acesso | Original | Ponte (AET-014) | **tlv (produção)** | A | B | C (experimento) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Dependentes (latência) | 0.27 | 11.90 | **1.92** | 11.94 | 1.91 | 0.81 |
| Independentes (vazão) | 0.27 | 11.94 | **1.95** | 12.01 | 1.95 | 0.86 |
| Leitura e escrita | 0.27 | 24.00 | **3.54** | 23.96 | 3.57 | 1.35 |
| Concorrentes, 4 threads | 0.29 | 12.18 | **2.00** | 12.31 | 2.03 | 0.90 |
| Janela com callback (ns por janela) | 1.95 | 100.1 | **13.95** | 99.6 | 12.95 | 6.40 |
| Carga do linker (ms) | 0.21 | 1.32 | **1.28** | 1.33 | 1.30 | 1.28 |

- **Ganho da `tlv`.** 83.8 % na latência, 83.6 % na vazão, 85.3 % na leitura e escrita e 86.1 % na janela, sobre a ponte medida na mesma sessão. Sobre os números da AET-014, 86.3 % na leitura e 87.4 % no par. Faixas: ponte dependente 11.82–12.36 ns, contra 1.88–2.03 ns da `tlv`. Janela da ponte 96.9–104.1 ns, contra 13.6–14.0 ns da `tlv`. A carga fica dentro da dispersão.
- **Componentes da ponte.** Quadro de 688 bytes 11.44 ns, acessor com thunk 1.39 ns, thunk sozinho 0.85 ns. A hipótese da prioridade 1 se confirma: o quadro responde por 96 % do custo.
- **Caminho real.** Com a `tlv`, o linker auditado executa da entrada até o primeiro `getpid` sem executá-lo, e a célula guarda o valor que o `msr` escreveu (`bionic-prefix.sh --adapted`). Nesse prefixo só o `msr` de 0xaa6ac executa, uma vez, e nenhum `mrs` executa (`bionic-prefix.sh --contagem`). A carga real no modo `process` tem mediana de 0.23 ms no original e 1.43 ms na adaptada, em 7 pares.
- **Carga.** Dos cerca de 1.06 ms acrescentados, o SHA-256 de identidade do linker (2.1 MB) leva 0.9–1.2 ms. A cópia leva 0.05–0.07 ms, a varredura 0.07–0.10 ms e a geração dos stubs 0.02 ms, contra 0.05 ms antes do buffer fixo.

| Estratégia | Instruções por acesso | Pilha temporária | Stubs no linker |
| --- | ---: | ---: | ---: |
| Ponte | 92 | 736 B | 40 B por sítio, 26 560 B |
| tlv | 20 (comum) ou 23 (x0, x16, x17, x18, LR, `msr`) | 32 ou 48 B | 44 ou 56 B mais 16 B de pool, 29 272 B com o alinhamento final |
| A | cerca de 95 | 736 B | 26 560 B |
| B | 14 | 32 B | 40 084 B |
| C | 7 na leitura | 0 B, ou 16 B no `msr` | 31 896 B |

As contagens incluem o `b` do sítio e o caminho rápido do thunk (8 instruções) ou de `pthread_getspecific` (3).

### Alternativas e decisões

| Alternativa | Fonte da convenção | Classificação | Decisão |
| --- | --- | --- | --- |
| Stub da convenção TLV: chamada direta ao thunk do descritor, salvando x0, x16, x17, LR e NZCV, com o destino como temporário | `CSR_Darwin_AArch64_TLS` no LLVM e caminho rápido de `_tlv_get_addr` desassemblado. O teste de todos os destinos e fontes detecta qualquer registrador alterado. Um controle negativo, que quebra a restauração de x17, falha. | Produção | **Adotada** como `Strategy::PRODUCTION` |
| A: `pthread_getspecific` no quadro completo | API pública | Produção | Descartada. Mesmo custo da ponte, porque o quadro domina. |
| B: `pthread_getspecific` com o corpo de 3 instruções conferido na seleção | Comportamento observado, não contratado | Requer ADR | Descartada. Empata com a `tlv` dentro da dispersão e exigiria ADR e recaída. |
| C: TSD direto por `TPIDRRO_EL0`, sem quadro nem chamada | ABI privada do Darwin | Experimento | Limite inferior. Só compila com `tls-variants`. |
| Acessor em Assembly (`cell.S`) no lugar do `thread_local!` do Rust | Descritor TLV gerado pelo próprio `.S` | Produção | Adotado. A célula deixa de depender do código que o rustc gera. |
| `mrs xzr` reescrito como NOP | Leitura de sistema sem efeito colateral | Produção | Adotado. O linker não tem o sítio, e a fixture própria cobre o caso. |
| Remover o salvamento de NZCV | O thunk não garante as flags | — | Descartada. São duas instruções, e o contrato não permite. |
| Cache persistente da identidade SHA-256 | — | — | Descartada. Abre uma janela TOCTOU entre conferência e uso. O hash duplicado da janela foi eliminado. |
| Pré-alocar a área de stubs (48 KiB), o inventário (8 KiB) e um buffer fixo por stub | — | Produção | Adotado. A geração caiu de 0.05 ms para 0.02 ms. |

### Hipóteses

| ID | Resposta |
| --- | --- |
| H1 | Parcialmente confirmada. A variante C custa 0.81–0.86 ns, contra 0.27 ns do original e 11.9 ns da ponte. Continua experimento. |
| H2 | Refutada. A variante A custa o mesmo que a ponte. O acessor responde por 1.4 ns, e o quadro por 11.4 ns. |
| H3 | Confirmada, sem necessidade de produção. A variante B chega a 1.95 ns, mas a `tlv` alcança o mesmo resultado com uma convenção do compilador. |
| H4 | Confirmada. A especialização por destino e operação é o que leva a `tlv` e a B a cerca de 2 ns. |
| H6 | Aberta. O SDK do macOS 27.0 não traz contrato público para estado por thread acessível sem chamada. O estado da sessão continua na célula TLV, resolvida no acoplamento. `TPIDR_EL0` pertence ao XNU, que guarda nele a CPU e o bit 48 do modo x18 (visto na desassemblagem de `os_set_custom_x18_abi_enabled`). x18 pertence ao Bionic. |

### Troca de ABI x18 (coordenação com a AET-091)

Bench separado, `tests/fixtures/thread-pointer/x18`, com assinatura ad hoc e o entitlement. Ele fica fora do binário de testes. Medianas de 11 rodadas de 10⁶ acessos, com x18 e o valor lido conferidos:

| ns por acesso | Modo normal | Modo custom |
| --- | ---: | ---: |
| Corpo do stub `tlv` | 1.65 | — |
| Par de trocas isolado | — | 4.58 |
| Quadro AAPCS64 completo e par de trocas | — | 12.35 |
| `tlv` com quadro, x18 salvo e par de trocas | — | 12.50 |
| TSD direto, sem troca (ABI privada) | — | 0.27 |

Com o modo ativo, o thunk TLV é uma chamada ao Darwin. Cada acesso precisa então do quadro completo e do par de trocas, e volta ao custo da ponte. Pontes locais, que não chamam o Darwin, não pagam a troca. A pendência H6 decide se a AET-091 pode ter TLS barato com o modo ligado. O Gate In precisa conferir o entitlement com `SecTask` antes da primeira troca. Sem o entitlement, a troca parece funcionar, o kernel desfaz o modo depois e, com os sinais bloqueados, a troca seguinte fica presa no `brk` da troca repetida.

### Instabilidades corrigidas

- **Reuso de endereço após `munmap`.** Os testes que provam a liberação passaram a rodar em processo próprio, com uma thread (`shared::testing::isolated`). Antes, outra thread do libtest podia reaproveitar o intervalo entre o `munmap` e a consulta. Resultado: 0 falhas em 40 execuções paralelas, contra 6 em 60 antes.
- **Controle nativo do Darwin.** `bench_window` conta as divergências do original, em que o XNU troca o `TPIDR_EL0` ([R01](../docs/research/registro.md#riscos)), e as registra à parte. A janela adaptada não admite nenhuma divergência.

### Riscos remanescentes

- A `tlv` depende da convenção do thunk TLV e de o primeiro campo do descritor ser o thunk. O observador confere que o pool resolve para `_tlv_get_addr`.
- FPSR não faz parte da convenção do thunk. O caminho rápido não o altera, e o teste de preservação o confere em todos os destinos.
- Uma thread convidada que não passe pelo acoplamento cai no caminho lento do dyld, que chama C++ na pilha do convidado.
- Sinais entregues dentro de um stub não foram testados, e a condição de revisão da ADR 011 continua aberta ([AET-017](017-sinais-e-contexto.md)).
- Integração com o trabalho em andamento da ponte de syscalls. `stub()` e a ponte de referência não mudaram, e os testes saíram de `mod.rs` para `tests.rs`. A área de stubs termina alinhada em 8 bytes, para os trechos que `add_linux_gates` acrescenta depois dela. `add_linux_gates` pode reaproveitar a identidade calculada por `prepare_with` em vez de recalcular o SHA-256. Num merge de ensaio fora do repositório principal, os conflitos foram só o bloco `extern` e o módulo de testes, e os testes passaram. O worker Linux, com a `tlv`, executou `getpid` e `gettid` e parou no mesmo `mmap` pendente, com os mesmos argumentos, que a ponte de referência.

## Investigação

Siga o QGK: resolver uma vez e invocar diretamente. Para cada alternativa, registre o mecanismo, a fonte que sustenta a convenção usada, o custo medido, o efeito sobre os contratos abaixo e a classificação na seção [Produção e experimentos](#produção-e-experimentos).

1. **Resolução única.** Resolver a célula TLS uma vez por thread ou por acoplamento, e não a cada acesso. Defina onde o valor resolvido fica e quando é invalidado: saída da thread, restauração da sessão anterior e troca de sessão.
2. **Acesso direto ao estado resolvido.** Verificar se o stub pode chegar à célula já resolvida sem nenhuma chamada. O registrador físico `TPIDR_EL0` pertence ao XNU: a AET-014 viu o valor se perder na suspensão, e o XNU guarda ali o número da CPU e o bit do modo x18. x18 pertence ao Bionic no linker auditado (veja as evidências). Se não existir uma posição por thread que dispense ABI privada do Darwin e registradores do convidado, registre essa conclusão e passe às alternativas com chamada mínima.
3. **Ponte inteiramente em Assembly.** Substituir a chamada ao acessor Rust, cuja convenção depende do compilador, por um caminho em Assembly com convenção interna comprovada. Só conta como comprovação uma interface pública documentada, ou uma convenção verificada no código-fonte da versão do Darwin em uso e por teste que detecte qualquer registrador alterado.
4. **Menos salvamentos.** Remover apenas os salvamentos de registradores que a ponte comprovadamente não modifica. A prova vem da desassemblagem e de um teste que preenche todos os registradores com padrões e confere cada um depois do acesso. Pela AAPCS64, um callee pode alterar a metade superior de v8–v15. Ela continua salva enquanto houver chamada a código não controlado.
5. **Stubs especializados.** Gerar stubs distintos para leitura e escrita e para os destinos que exigem tratamento próprio (x16, LR, XZR). O objetivo é eliminar idas à pilha que o caso não precisa.

## Ordem dos experimentos

| Prioridade | Experimento | Estado |
| --- | --- | --- |
| 1 | Desassemblar o acessor Rust atual | Feito. Veja o resultado abaixo. |
| 2 | Ponte em Assembly com API pública (variante A) | Feito. Descartada. |
| 3 | Reduzir a preservação comprovadamente desnecessária (variante B) | Feito. Descartada a favor da `tlv`. |
| 4 | Especializar MRS, MSR e XZR | Feito. Adotado na `tlv`. |
| Referência | TSD direto (variante C) | Medido como limite inferior. |
| Depois | SHA-256 e geração dos buffers na carga do linker | Feito. Veja a seção Carga. |

**Resultado da prioridade 1.** Medido no build release do HEAD `ea5ff80`. `aether_current_tls_cell` é `stp x29, x30` → `adrp`/`add` do descritor TLV → `ldr x8, [x0]` → `blr x8` → `ldp` → `ret`. Não há ramo de inicialização preguiçosa: a célula tem inicializador constante, e o custo do acessor é o do caminho rápido de `_tlv_get_addr`. Por isso a hipótese de trabalho é que os 14.27 ns por leitura vêm sobretudo do quadro de 688 bytes da ponte, com Q0–Q31, e não do acessor. A medição separada do quadro e do acessor confirma ou descarta essa hipótese.

## Estrutura QGK

A estratégia é escolhida uma vez, antes de os stubs serem publicados em RX, e fica gravada nos próprios bytes dos stubs. O hot path não tem dispatcher: nenhum desvio no acesso depende de estado que escolha a estratégia em tempo de execução.

| Etapa | Quando | Responsabilidade |
| --- | --- | --- |
| Seleção por sessão | Antes da publicação RX | Conferir versão do macOS, artefato auditado, entitlements e o perfil de build. Escolher a estratégia e gerar os stubs para ela. A escolha não muda durante a sessão. |
| Resolução por thread | No acoplamento da thread à sessão | Estabelecer a célula ou o slot da thread, por exemplo com `pthread_key_create` uma vez por sessão e `pthread_setspecific` por thread. |
| Execução direta | Em cada acesso | O stub especializado faz a operação e volta, sem consulta de estratégia. |
| Desacoplamento com limpeza | Na saída da thread e no fim da sessão | Limpar o slot da thread, liberar a chave e desfazer os modos ligados. Conferir que nenhum valor resolvido sobrevive e que cada destrutor roda uma vez. |

A especialização é feita por operação, sem abstração genérica nova. No acoplamento, cada sítio recebe o código da sua operação: `mrs` (leitura), `msr` (escrita) ou o caso `xzr`. Na execução, o ARM64 roda direto, sem resolver a estratégia. No desacoplamento, o estado é invalidado e os recursos são liberados.

Na seleção, os limites também entram nos bytes: o índice do slot vira imediato de `ldr` (até 4095 palavras) e o deslocamento entra no literal do stub. Um valor fora do limite faz a seleção recair na baseline antes da publicação.

## Especialização de MRS e MSR

**MRS (663 sítios).** Investigar um stub sem quadro de pilha, sem chamada externa e sem modificar nenhum registrador além do destino, usando o próprio `Xd` como temporário. Por exemplo, com acesso direto ao TSD:

```
mrs  Xd, TPIDRRO_EL0
ldr  Xd, [Xd, #8 * chave]
b    retorno
```

`mrs xzr` vira um retorno sem efeito. O stub não altera NZCV, SIMD nem a pilha. Esse é o limite inferior de custo do desenho. Hoje ele só se viabiliza com ABI privada do Darwin (veja abaixo), por isso a forma acima vale como experimento até haver contrato público. Para produção, registre qual é a forma sem quadro alcançável com interfaces públicas ou demonstre que não existe.

**MSR (um sítio).** Preservar apenas os temporários que a operação efetivamente usa. Escolha um temporário diferente de `Xs`, reserve 16 bytes de pilha para manter o alinhamento e restaure antes de voltar. `Xs = xzr` grava zero. Meça primeiro quantas vezes o sítio executa no bootstrap: se for uma vez por thread, a prioridade é a correção, não o custo.

## Produção e experimentos

Cada variante recebe uma das classificações abaixo.

| Classificação | O que permite |
| --- | --- |
| Produção | Só interfaces públicas do SDK e convenções comprovadas como descrito no item 3 da investigação. Pode substituir a baseline se cumprir os critérios. |
| Requer ADR | Depende de comportamento observado, mas não contratado, de uma interface pública, como o corpo de três instruções de `pthread_getspecific`. Só entra em produção com uma decisão registrada, conferência na seleção e recaída na baseline. |
| Experimento | Usa ABI privada do Darwin: posições do TSD por `TPIDRRO_EL0`, índice da chave igual ao slot, bit 48 de `TPIDR_EL0`. Serve para medir o limite de desempenho possível e nunca entra no runtime de produção. |

| Variante | Mecanismo | Classificação | Hipótese |
| --- | --- | --- | --- |
| A | `pthread_getspecific` com preservação completa da ABI | Produção | H2 |
| B | `pthread_getspecific` com preservação reduzida, condicionada à implementação verificada | Requer ADR | H3 |
| C | Acesso direto ao TSD em Assembly puro | Experimento | H1 |

### Pontos a conferir antes de implementar

| Ponto | Situação |
| --- | --- |
| Caminho de chamada de `pthread_getspecific` | Num binário C do host, a chamada é `b` para o stub `adrp x16; ldr x16, [GOT]; br x16`. O GOT é ligado na carga por chained fixups, sem lazy binding, e só x16 é alterado no trajeto. Conferir o mesmo caminho no binário do Aether, inclusive veneers do linker. |
| Base do TSD por `TPIDRRO_EL0` | Em 7 threads, a base ficou alinhada em 8 bytes, a `self + 0xe0`, sem bits extras. A leitura pela base coincidiu com `pthread_getspecific`. O dyld aplica `& ~7` por precaução, e a variante C faz o mesmo. |
| Índice da chave | A primeira chave criada num processo C no macOS 27.0 foi 258. O valor é lido em tempo de execução e entra como imediato só abaixo de 4096. |
| Preservação dos GPR | Todos ficam intactos, exceto o destino do `mrs`, que recebe o novo valor. |
| `mrs xzr` | O linker auditado não tem esse sítio. A leitura de `TPIDR_EL0` não tem efeito colateral, então eliminá-la não muda o comportamento observável. A confirmação vem de uma fixture própria. |
| Sessões | A chave pthread só é liberada depois que todas as threads acopladas se desacoplaram. `pthread_key_delete` não roda destrutores. |
| Sinais | Testar interrupções em pontos diferentes da ponte: antes do quadro, durante o salvamento, na chamada e na restauração. |
| Benchmarks | Separar latência, throughput e custo de transição entre ABIs, inclusive o par de trocas de x18 se a AET-091 adotar o modo. |

Os experimentos rodam isolados, num alvo de benchmark próprio que o build de produção não compila. Os stubs publicados e o Assembly do Aether em produção não contêm `mrs TPIDRRO_EL0` nem escrita em `TPIDR_EL0`, o que é conferido por inspeção dos bytes gerados.

## Referências e evidências

A pesquisa de 04/12/2026 separou fatos medidos aqui, afirmações de terceiros e hipóteses. As medições foram feitas no macOS 27.0 (SDK 27.0), num Apple M3, e no Android 15 de referência.

### Fatos verificados

| Fonte | Fato |
| --- | --- |
| Linker auditado (`linker64` do Android de referência, mesmo SHA-256) | 663 `mrs` e 1 `msr` de `TPIDR_EL0`. x18 aparece em duas instruções: `mov x18, x19` em `__init_additional_stacks`, que instala a shadow call stack da thread, e um `stp x18, x19` no unwinder. O Bionic usa x18, e o Aether não pode reservá-lo para si neste artefato. |
| XNU (`libsyscall/os/tsd.h`) | No arm64, `_os_tsd_get_base` lê `TPIDRRO_EL0`. `TPIDR_EL0` guarda o número da CPU (máscara `0xfff`). Os slots 0–9 do TSD são reservados ao sistema. O cabeçalho não está no SDK público. |
| libpthread (`pthread_tsd.c`, `tsd_private.h`) | `pthread_getspecific(key)` é `_pthread_getspecific_direct(key)`: a chave é o índice do slot no TSD. Pelo código-fonte, as chaves dinâmicas começam em 10. No host, a primeira chave de um processo C foi 258. `tsd_private.h` não está no SDK público. |
| `pthread_getspecific` desassemblado no host | `mrs x8, TPIDRRO_EL0; ldr x0, [x8, x0, lsl #3]; ret`. Altera só x0 e x8. Comportamento observado, não contrato. |
| `_tlv_get_addr` desassemblado no host (dyld) | O caminho rápido lê o descritor, aplica `TPIDRRO_EL0 & ~7`, carrega o slot e soma o deslocamento, alterando x0, x16 e x17. O caminho lento salva x1–x16 e Q0–Q7 e chama `instantiateVariable`. |
| Modo custom de x18 | Os fatos do SDK, o teste do entitlement e o custo de 4.7 ns por par de trocas estão na [AET-091](091-x18-e-shadow-call-stack.md#fatos-medidos). Com o modo ativo, toda ponte que chama o Darwin, inclusive as variantes A e B, soma um par de trocas por acesso. |
| [Dart SDK #64103](https://github.com/dart-lang/sdk/issues/64103) | Mede `_tlv_get_addr` como chamada indireta por descritor no M3 Pro. A leitura inline de `TPIDRRO_EL0` mais um slot de `pthread_key` levou 0.74 ns, contra 1.25 ns de `thread_local` e 1.50 ns de `pthread_getspecific`. Os mantenedores aceitaram a regressão em vez de depender desse layout, salvo necessidade comprovada. |

### Afirmações de terceiros, não verificadas aqui

- **LLVM ([commit 28e980f](https://github.com/llvm/llvm-project/commit/28e980fbdd724fa193681316adbfb41e115106d3), `AArch64StackTagging`).** O comentário diz que `TPIDRRO_EL0` "became part of the ABI to access TSD on recent versions of OS" e que o Darwin reserva o slot 231 para sanitizers. É indício de estabilidade, não documentação pública da Apple.
- **[Mac.apk](https://github.com/kksimp/Mac.apk), AGPL-3.0.** Serve só de leitura: nenhum código é copiado. O projeto substitui o Bionic por um shim e reescreve sequências `mrs TPIDR_EL0; ldr [+0x28]` de proteção de pilha. Ele liga a preservação de x18 gravando direto o bit 48 de `TPIDR_EL0` (`MACHDEP_TPIDR_FLAG_PRESERVE_X18`), um mecanismo privado, em vez da API pública.
- **Wine ([MR 12716](https://list.winehq.org/hyperkitty/list/wine-gitlab@list.winehq.org/thread/XFL3OGU664BRVF7WJN6GJKCKMRQSWQA2/), [wine-devel](https://list.winehq.org/hyperkitty/list/wine-devel@list.winehq.org/thread/CKG5CEN2BE5VRXZ7O7NX4YUSBH3247WH/)).** Usa o modo custom de x18 para o TEB do Windows. Cita o macOS 26.5 e entitlements restritos para o conjunto de recursos. O header do SDK diz 26.4.
- **[mach9](https://github.com/athei/mach9/issues/241) e [Hadron](https://github.com/Broyojo/hadron/blob/main/docs/architecture.md).** Assinam com `com.apple.security.custom-x18-abi-toggle`. O Hadron o descreve como irrestrito e mediu cerca de 19 ns por par liga/desliga.

### Hipóteses de pesquisa

| ID | Hipótese | Como decidir |
| --- | --- | --- |
| H1 | O MRS sem quadro por `TPIDRRO_EL0` e slot de chave chega perto do custo original (0.32 ns). | Experimento isolado, com variante e baseline intercaladas. Fica como limite superior, sem produção. |
| H2 | Trocar o acessor Rust (`_tlv_get_addr` por descritor) por `pthread_getspecific`, salvando tudo o que a AAPCS64 permite alterar, já reduz o custo de forma mensurável. | Benchmark nos seis cenários. Classificação: produção. |
| H3 | Salvar só o que `pthread_getspecific` comprovadamente altera, com os bytes da função conferidos na seleção e recaída na baseline, aproxima-se de H1. | Experimento primeiro. Para produção, ADR e prova de detecção quando a função mudar. |
| H4 | Os stubs especializados (destino como temporário, sem ida à pilha para x16 e LR) reduzem custo em qualquer estratégia. | Medir a especialização separada da troca de estratégia. |
| H5 | Movida para a [AET-091](091-x18-e-shadow-call-stack.md). x18 nunca guarda o TLS do Aether. | Fora do escopo desta tarefa. |
| H6 | Um contrato público para TSD direto ou para estado por thread acessível sem chamada pode surgir, e só então H1 vira candidato a produção. | Reavaliar a cada nova versão do macOS e do SDK. |

## Restrições

- Sem ABI privada do Darwin no runtime de produção: posições do TSD por `TPIDRRO_EL0`, layout interno de `pthread` e bits de controle de `TPIDR_EL0`. Experimentos isolados podem usá-los para medir o limite possível.
- Nenhum registrador do convidado reservado sem prova do Android de referência. x18 segue com contrato próprio e é usado pelo Bionic no linker auditado.
- Um entitlement novo no runner muda o perfil de assinatura e depende da [AET-037](037-perfil-runner-macos.md).
- A ABI é preservada: GPR, SP, Q0–Q31, NZCV, FPCR e FPSR ficam intactos depois de cada acesso, inclusive nos destinos x16, LR e XZR.
- W^X preservado: os stubs são publicados uma única vez em RX, antes da execução. Nenhum caminho escreve em código executável depois disso.
- Isolamento por thread: cada thread enxerga somente a própria célula, também depois de suspensão e retomada.
- Ciclo de vida: nenhum valor resolvido sobrevive à thread ou à sessão que o resolveu, e cada destrutor executa uma única vez.
- Outros desvios que compartilhem a ponte, como os de syscall do bootstrap, mantêm o comportamento atual. A especialização vale só para o caminho de TLS.
- Sinais: a entrega de um sinal dentro da ponte continua uma condição de revisão da ADR 011. Uma alternativa que mude a pilha ou os registradores usados pela ponte registra como isso afeta essa condição. A coordenação é com a [AET-017](017-sinais-e-contexto.md).

## Benchmarks

Os cenários rodam no mesmo harness, com a baseline e cada alternativa intercaladas na mesma sessão da máquina. As variantes experimentais rodam no mesmo harness, num alvo isolado.

| Cenário | O que mede |
| --- | --- |
| Acessos dependentes | Latência: cada leitura alimenta o endereço ou o valor da seguinte |
| Acessos independentes | Throughput: leituras sem dependência entre si |
| Leitura e escrita | Par na mesma célula, com a escrita conferida pela leitura seguinte |
| Concorrentes | Várias threads ao mesmo tempo, cada uma conferindo a própria célula |
| Callbacks | Janela com saída para o host e retorno ao convidado |
| Caminho real | Carga do linker e execuções de cada sítio TLS (`mrs` e o `msr`) no bootstrap |

Registre a mediana, a dispersão e as amostras brutas, o piso do laço de controle, o build, a máquina e a versão do macOS.

## Critérios de conclusão

- [x] Registrar cada alternativa investigada, com mecanismo, fonte da convenção, custo medido, classificação (produção, requer ADR ou experimento) e decisão.
- [x] Responder às hipóteses H1 a H4 e H6 com evidência ou registrar por que continuam abertas.
- [ ] Medir a baseline e as alternativas nos seis cenários, com as amostras brutas e o limite experimental ao lado das variantes de produção. Cinco cenários foram medidos, e a carga do linker também. No caminho real, a contagem cobre o bootstrap só até a primeira syscall. Ela depende da ponte de syscalls da AET-012.
- [x] Mostrar que a estratégia é escolhida antes da publicação RX e que o hot path não tem dispatcher. `Plan::resolve` e `Plan::site` só rodam em `prepare_with`, antes de `Reservation::load` publicar RX.
- [x] Mostrar que o build de produção não contém acesso a ABI privada do Darwin nos stubs nem no Assembly do Aether. Isso é conferido pelo teste `production_code_never_reads_tpidrro`, pelo observador do linker e por inspeção de `cell.S` e `slot.S`.
- [x] Executar sem regressão os testes diferenciais e de regressão da AET-014 com a alternativa candidata, entre eles:
  - duas threads com suspensão e retomada;
  - preservação de GPR, SP, Q0–Q31, NZCV, FPCR e FPSR;
  - destinos x16, LR e XZR;
  - restauração da sessão anterior;
  - destrutores executados uma vez;
  - as observações do linker no Android de referência.
- [x] Substituir a ponte somente se o ganho superar a dispersão observada entre repetições da própria baseline nos cenários dependente e de callback, sem piora fora dessa dispersão nos demais.
- [x] Atualizar a ADR 011 com a decisão, as alternativas e a condição de revisão, e manter a baseline atual como variante de referência no harness.
- [x] Verificar a baseline do M00.

[Referência de escopo](../docs/decisions/decisoes.md#adr-011--ponteiro-de-thread-android-no-backend-macos)
