# AET-090 — Otimizar o hot path de TLS do convidado

**Estado** — Planejada.  
**Dependências** — [AET-014](014-tls-e-registros.md).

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
| 2 | Ponte em Assembly com API pública (variante A) | A executar |
| 3 | Reduzir a preservação comprovadamente desnecessária (variante B) | A executar |
| 4 | Especializar MRS, MSR e XZR | A executar |
| Referência | TSD direto (variante C) | Experimento isolado. Não é solução de produção. |
| Depois | SHA-256 e geração dos buffers na carga do linker | Fora do caminho recorrente |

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

- [ ] Registrar cada alternativa investigada, com mecanismo, fonte da convenção, custo medido, classificação (produção, requer ADR ou experimento) e decisão.
- [ ] Responder às hipóteses H1 a H4 e H6 com evidência ou registrar por que continuam abertas.
- [ ] Medir a baseline e as alternativas nos seis cenários, com as amostras brutas e o limite experimental ao lado das variantes de produção.
- [ ] Mostrar que a estratégia é escolhida antes da publicação RX e que o hot path não tem dispatcher.
- [ ] Mostrar que o build de produção não contém acesso a ABI privada do Darwin nos stubs nem no Assembly do Aether.
- [ ] Executar sem regressão os testes diferenciais e de regressão da AET-014 com a alternativa candidata, entre eles:
  - duas threads com suspensão e retomada;
  - preservação de GPR, SP, Q0–Q31, NZCV, FPCR e FPSR;
  - destinos x16, LR e XZR;
  - restauração da sessão anterior;
  - destrutores executados uma vez;
  - as observações do linker no Android de referência.
- [ ] Substituir a ponte somente se o ganho superar a dispersão observada entre repetições da própria baseline nos cenários dependente e de callback, sem piora fora dessa dispersão nos demais.
- [ ] Atualizar a ADR 011 com a decisão, as alternativas e a condição de revisão, e manter a baseline atual como variante de referência no harness.
- [ ] Verificar a baseline do M00.

[Referência de escopo](../docs/decisions/decisoes.md#adr-011--ponteiro-de-thread-android-no-backend-macos)
