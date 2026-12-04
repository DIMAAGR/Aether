# AET-015 — Comparar contratos Linux de memória

**Estado** — Concluída no recorte Bionic ARM64 de 16 KiB da referência.

**Dependências** — [AET-005](005-suite-diferencial.md), [AET-006](006-segmentos-e-protecoes.md).

## Entrega

Validar o subconjunto de operações de memória exigido pela fixture dinâmica.

## Critérios de conclusão

- [x] Comparar tamanho de página, mapeamento, alteração de proteção e liberação com a referência. Feito para a memória anônima criada pelo convidado ([resultado](#resultado-parcial)).
- [x] Comparar também erro para alinhamento ou proteção fora do recorte e a proteção efetiva no Mac.
- [x] Verificar mprotect e PR_SET_VMA na imagem durante o bootstrap. A política e os testes locais estão implementados. [ADR 012](../docs/decisions/decisoes.md#adr-012--proteções-de-dados-e-relro-no-espaço-convidado)
- [x] Atender o `mmap` de arquivo (`MAP_PRIVATE|MAP_FIXED` das bibliotecas, `MAP_SHARED` das propriedades). Depende do contrato de descritores da [AET-067](067-system-probe-recursos.md).

[Referência de escopo](../docs/research/art.md)

## Resultado parcial

**Recorte pelo trace.** O `strace` do `bionic-entry` no Android 15 de referência (kernel 6.6.30, páginas de 16 KiB) registrou 110 `mmap`, 83 `mprotect`, 40 `munmap`, 9 `mremap` e 53 `prctl` até o `exit_group(40)`. Na memória anônima, o bootstrap usa:

- `mmap` privado com endereço livre, inclusive tamanhos fora da página (1104, 13080) e reservas `PROT_NONE` de 16 MiB e de 2 GiB com `MAP_NORESERVE`;
- `MAP_FIXED` anônimo dentro dessas reservas, na carga de bibliotecas;
- `mprotect` entre `---`, `r--` e `rw-`, inclusive a guarda da pilha de sinal;
- `munmap` total e parcial;
- `mremap(MREMAP_MAYMOVE|MREMAP_FIXED)` de uma página para a reserva da sombra CFI;
- `prctl(PR_SET_VMA, PR_SET_VMA_ANON_NAME)`, que nomeia regiões.

**Implementação.**
- `platform::memory::anonymous` aplica `mmap`, `mprotect`, `munmap` e `mach_vm_remap` a intervalos de dados. A fronteira recusa `ReadExecute`, e o tipo `Protection` não tem RWX.
- `subsystems::linux` interpreta os números e os argumentos Linux e mantém o `AddressSpace` do convidado: os intervalos anônimos que ele criou.
- Fora desses intervalos, um endereço que o host também não mapeia aparece como não mapeado (`ENOMEM`, `EFAULT` ou sucesso no `munmap`, como no Linux). Se o host o mapeia, a syscall fica pendente e o worker para sem executá-la. Nenhum `errno` é inventado para cobrir o que falta.
- `PROT_EXEC` em memória anônima é negado com `EACCES`, por W^X.
- A ponte `svc` do bootstrap e a suíte diferencial passam pela mesma função, `aether::linux::syscall`.

**Prova diferencial.** Seis roteiros em [`tests/fixtures/linux-memory`](../tests/fixtures/linux-memory/README.md) rodam por syscalls cruas no Android (`aether-ref linux-memory`) e pela fronteira do Aether no Mac (`differential linux-memory`). Cada passo é comparado: retorno, `errno`, proteção efetiva da página (`/proc/self/maps` contra Mach VM) e conteúdo lido.

| Caso | Contrato | Aether (macOS 27.0, M3) | Android 15 de referência |
| --- | --- | --- | --- |
| `memory_bootstrap` | Página de 16 KiB, mapeamentos do bootstrap, guarda, alternância R/RW, nomes e liberação | 26 passos iguais | Mesmos 26 passos |
| `memory_fixed` | `MAP_FIXED` numa reserva, páginas substituídas zeradas, buraco por `munmap` parcial, `mprotect` que muda até o buraco e devolve `ENOMEM` | Equivalente | Equivalente |
| `memory_errors` | `EINVAL` de tamanho zero, tipo ausente, offset e endereços desalinhados, bit de proteção desconhecido; `ENOMEM` em página não mapeada; `munmap` repetido sem erro | Equivalente | Equivalente |
| `memory_remap` | Movimento para a reserva de 2 GiB com conteúdo e proteção; `EINVAL` por flags, alinhamento e sobreposição; `EFAULT` com a origem já movida, sem desfazer o destino | Equivalente | Equivalente |
| `memory_wx_mmap` | `mmap` anônimo RWX | `EACCES` | Mapeado |
| `memory_exec_mprotect` | `mprotect` que acrescenta execução | `EACCES` | Aceito |

Os quatro primeiros são equivalentes. Os dois últimos são diferenças registradas de segurança: a política W^X do Aether nega o que o domínio shell da referência permite ([evidência](../tests/differential/resultados/aet-015-android15-16k.json)).

**Primeiro prefixo do bootstrap.** No worker (`differential linux-worker`), o linker auditado recebeu o `mmap` anônimo de 16 KiB e parou na syscall seguinte do trace Android, `set_tid_address` (96), que pertence à [AET-016](016-sincronizacao-e-identidade.md).

**Testes sem emulador.**
- `platform::memory::anonymous`: substituição com páginas zeradas, recusa de execução, movimento com conteúdo e proteção, validação de alinhamento.
- `subsystems::linux::memory`: posse dos intervalos, ordem dos erros, `mprotect` parcial e recusa da memória do host.
- `tests/differential/checks.rs`: o classificador compara cada passo e só admite diferença registrada na última syscall.

**QGK: o `AddressSpace`.** Os oito critérios para introduzir o índice de intervalos:

1. Consumidor concreto: o bootstrap Bionic e a suíte diferencial.
2. A alternativa sem índice entregaria `munmap`, `mprotect` e `MAP_FIXED` do convidado a qualquer memória do processo, inclusive a do Aether. O índice é um vetor dentro de um tipo, sem trait nem registro global além do estado do processo convidado.
3. O dono é `subsystems::linux`, sobre `platform::memory`, sem ciclo.
4. Fora do caminho quente: uma syscall de memória já cruza o kernel.
5. O índice vive com o processo convidado, que é descartável. Cada operação só altera o índice depois que o kernel confirma o efeito.
6. Não duplica mecanismo Android: é a visão do kernel Linux, que o host não fornece.
7. Não é garantia de segurança: delimita o que o convidado pode alterar, sem validação de sandbox.
8. Revisar quando a imagem do intérprete e o `mmap` de arquivo entrarem no espaço do convidado.

**Limites conhecidos.**
- Os nomes de `PR_SET_VMA_ANON_NAME` pertencem à visão Linux do convidado. O Darwin mantém seu próprio mapa sem esses nomes.
- Um `mremap` cuja origem abrange intervalos com proteções diferentes é aceito como um só. O Linux exige uma única VMA e devolveria `EFAULT`.
- `mremap` que muda o tamanho, sem `MREMAP_FIXED` ou com `MREMAP_DONTUNMAP` fica pendente.
- `MAP_SHARED` anônimo e os bits `PROT_SEM`, `PROT_BTI` e `PROT_MTE` também ficam pendentes.

[mm/mmap.c](https://github.com/torvalds/linux/blob/v6.6/mm/mmap.c) · [mm/mprotect.c](https://github.com/torvalds/linux/blob/v6.6/mm/mprotect.c) · [mm/mremap.c](https://github.com/torvalds/linux/blob/v6.6/mm/mremap.c) · [Sombra CFI do linker](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker_cfi.cpp)

## Proteções da imagem do intérprete

Offsets da revisão em bionic.lock, conferidos no trace Android e nos program headers. A base foi obtida por clear_child_tid em +0x17cd30. O worker executou essas chamadas no linker real. A suíte valida a ordem e as permissões efetivas com Mach VM.

| Faixa relativa | Android | Política Aether |
| --- | --- | --- |
| 0x160000 a 0x16c000 | RELRO próprio, mprotect para R | A primeira proteção R sela as páginas |
| 0x170000 a 0x188000 | BSS, nomeação de 96 KiB | Nomeação admitida em páginas integralmente BSS. O nome fica no espaço Linux da sessão |
| 0x178000 a 0x17c000 | mprotect para R, depois RW, depois R | Alternância admitida em dados originalmente graváveis fora do RELRO |

A AET-067 resolve o descritor. A AET-015 possui a validação e o mapeamento. A AET-012 integra o resultado quando o linker alcançar openat e o primeiro mmap de arquivo.

[Evidência do bootstrap](../tests/differential/resultados/aet-016-bootstrap.json) · [Resultado diferencial](../tests/differential/resultados/aet-016-android15-16k.json)

## Arquivo no espaço de endereços

O novo roteiro confere offset de 16 KiB, substituição de apenas uma página da reserva, permissões efetivas, cópia na escrita, conteúdo preservado após close, EBADF do descritor fechado, EINVAL por offset desalinhado, EACCES em escrita de mapeamento compartilhado somente leitura e remoção do intervalo. A política retém a modalidade do mapeamento quando um intervalo é dividido. O backend mapeia o arquivo já resolvido. O pedido RX de arquivo requer admissão de ELF e adaptação das instruções auditadas antes da execução no host. A prova `memory_file_rx` confirma endereço fixo, guarda preservada, página RX após `close`, retorno ARM64 42 e remoção do intervalo nos dois sistemas.

[Relatório diferencial do M02](../tests/differential/resultados/m02-contratos-android15-16k.json)

## Validação de encerramento

O linker original aplicou a primeira transição R a `+0x160000..+0x16c000` e selou seu RELRO, nomeou 96 KiB de BSS como `.bss` e alternou `+0x178000..+0x17c000` entre R, RW e R. A comparação exige a sequência e as proteções efetivas observadas. A carga efetuou ainda as cinco transições RELRO das dependências auditadas, todas confirmadas em R. A implementação mantém a propriedade dos mapeamentos e dos stubs até o último intervalo associado ser liberado. A baseline conserva as recusas W^X e a diferença execute-only. [Diferencial M02](../tests/differential/resultados/m02-bootstrap-android15-16k.json)
