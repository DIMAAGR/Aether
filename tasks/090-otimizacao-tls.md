# AET-090 — Otimizar o hot path de TLS do convidado

**Estado** — Planejada.  
**Dependências** — [AET-014](014-tls-e-registros.md).

Tarefa técnica de desempenho. Nenhuma tarefa depende dela e ela não entra no caminho crítico do bootstrap Bionic ([AET-012](012-bionic-e-linker.md)), que continua sobre a ponte atual. Execute-a em paralelo, sem refatorar o resto do backend.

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

Os números de referência abaixo são do M3, em release, com mediana de sete amostras. Eles vêm de `tests/differential/tls_window.rs` ([AET-014](014-tls-e-registros.md#custo-no-m3)).

| Operação | Original | Adaptada |
| --- | ---: | ---: |
| Leitura isolada | 0.32 ns | 14.27 ns |
| Par leitura e escrita | 0.32 ns | 28.14 ns |
| Janela com callback | 2.90 ns | 132.60 ns |
| Carga do linker | 0.21 ms | 1.45 ms |

Esse benchmark mede o throughput de uma janela sintética. Ele não é a latência de uma aplicação real.

## Investigação

Siga o QGK: resolver uma vez e invocar diretamente. Para cada alternativa, registre o mecanismo, a fonte que sustenta a convenção usada, o custo medido e o efeito sobre os contratos abaixo.

1. **Resolução única.** Resolver a célula TLS uma vez por thread ou por acoplamento, e não a cada acesso. Defina onde o valor resolvido fica e quando é invalidado: saída da thread, restauração da sessão anterior e troca de sessão.
2. **Acesso direto ao estado resolvido.** Verificar se o stub pode chegar à célula já resolvida sem nenhuma chamada. A AET-014 descartou o registrador físico, porque a suspensão perdeu o valor, e x18. Se não existir uma posição por thread que dispense offsets privados do Darwin e registradores do convidado, registre essa conclusão e passe às alternativas com chamada mínima.
3. **Ponte inteiramente em Assembly.** Substituir a chamada ao acessor Rust, cuja convenção depende do compilador, por um caminho em Assembly com convenção interna comprovada. Só conta como comprovação uma interface pública documentada, ou uma convenção verificada no código-fonte da versão do Darwin em uso e por teste que detecte qualquer registrador alterado.
4. **Menos salvamentos.** Remover apenas os salvamentos de registradores que a ponte comprovadamente não modifica. A prova vem da desassemblagem e de um teste que preenche todos os registradores com padrões e confere cada um depois do acesso. Lembre que, pela AAPCS64, um callee pode alterar a metade superior de v8–v15. Ela continua salva enquanto houver chamada a código não controlado.
5. **Stubs especializados.** Gerar stubs distintos para leitura e escrita e para os destinos que exigem tratamento próprio (x16, LR, XZR). O objetivo é eliminar idas à pilha que o caso não precisa.

## Restrições

- Sem offsets privados do Darwin: posições do TSD por `TPIDRRO_EL0` e layout interno de `pthread`.
- Nenhum registrador do convidado reservado sem prova do Android de referência. x18 segue com contrato próprio.
- A ABI é preservada: GPR, SP, Q0–Q31, NZCV, FPCR e FPSR ficam intactos depois de cada acesso, inclusive nos destinos x16, LR e XZR.
- W^X preservado: os stubs são publicados uma única vez em RX, antes da execução. Nenhum caminho escreve em código executável depois disso.
- Isolamento por thread: cada thread enxerga somente a própria célula, também depois de suspensão e retomada.
- Ciclo de vida: nenhum valor resolvido sobrevive à thread ou à sessão que o resolveu, e cada destrutor executa uma única vez.
- Outros desvios que compartilhem a ponte, como os de syscall do bootstrap, mantêm o comportamento atual. A especialização vale só para o caminho de TLS.
- Sinais: a entrega de um sinal dentro da ponte continua uma condição de revisão da ADR 011. Uma alternativa que mude a pilha ou os registradores usados pela ponte registra como isso afeta essa condição. A coordenação é com a [AET-017](017-sinais-e-contexto.md).

## Benchmarks

Os cenários rodam no mesmo harness, com a baseline e cada alternativa intercaladas na mesma sessão da máquina.

| Cenário | O que mede |
| --- | --- |
| Acessos dependentes | Latência: cada leitura alimenta o endereço ou o valor da seguinte |
| Acessos independentes | Throughput: leituras sem dependência entre si |
| Leitura e escrita | Par na mesma célula, com a escrita conferida pela leitura seguinte |
| Concorrentes | Várias threads ao mesmo tempo, cada uma conferindo a própria célula |
| Callbacks | Janela com saída para o host e retorno ao convidado |
| Caminho real | Carga do linker e número de acessos TLS executados no bootstrap |

Registre a mediana, a dispersão e as amostras brutas, o piso do laço de controle, o build, a máquina e a versão do macOS.

## Critérios de conclusão

- [ ] Registrar cada alternativa investigada, com mecanismo, fonte da convenção, custo medido e decisão.
- [ ] Medir a baseline e as alternativas nos seis cenários, com as amostras brutas.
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
