# AET-249 · Travas e destino de ioctl Binder

Investigação em 6ffb8fe2 após [submissão](migracao_binder.md). Em src/subsystems/linux/binder.rs:79–253, a chamada 29 passa pelo dispatch, abre a tabela FILES e distingue o arquivo local, o domínio Android e descritores externos. O processo HIDL pode configurar a própria instância, mas não usar o domínio. As sete operações aceitas estão em três listas sobrepostas. A seleção é local e não custa uma consulta remota. A trava SPACE é adquirida antes do despacho e solta imediatamente em THREAD_EXIT ou WRITE_READ. O comando desconhecido também a adquire. write_read, a partir de 281, sempre relê as faixas usando os seus próprios guardas. Preservar esse trabalho, a revalidação após node_counts e a separação entre arquivos, memória e domínio.

Conferidos [driver do Android](https://android.googlesource.com/kernel/common/+/refs/heads/android-mainline/drivers/android/binder.c), especialmente binder_ioctl, [UAPI](https://android.googlesource.com/kernel/common/+/refs/heads/android-mainline/include/uapi/linux/android/binder.h) e [visão de Binder](https://source.android.com/docs/core/architecture/ipc/binder-overview). O encerramento opera sobre a thread. Os argumentos de versão e contagens exigem cópia. Referência de leitura, sem incorporar código ou build do kernel, sem mudar ABI, política ou serviços e sem alegar diferencial.

R249-IOC1 usa o dispatcher real com arquivos, domínio, cópias, TID e mutexes controlados para contar aquisições de SPACE em comandos sem acesso próprio. Exigir zero fora das cópias e nenhuma trava de FILES ou SPACE na entrada de write_read e thread_exit. IOC2 verifica versão, máximo de threads, spam, contexto, contagens, erros de acesso e mudança após a ida ao domínio. Exigir duas verificações distintas ao ler e escrever contagens. IOC3 contrasta arquivo comum ou ausente, isatty, admissão, HIDL e comando desconhecido com manutenção de errno e nenhuma busca de domínio vedada. IOC4 exige a fachada, um único conjunto de classes de pedido e o filho ioctl privado. Preservar HAS_TRANSPORT e a posse das filas no pai, manter errno específicos e os pilotos SUB e FE, sem mexer na versão Android. Reverter reunindo filho e fachada, adaptando apenas origens dos pilotos da campanha. Os contadores não estimam latência.
## Resultados de 29/12/2026

macOS arm64, rustc 1.100.1 em edição 2024 e Python 3.11. Um seletor por invocação de `evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.binder_ioctl.BinderIoctl.test_space`. Recibos run-20261229-. A montagem inicial omitiu PartialEq em Pending, E0369 em 031406.Vpup8i3z, 031407.1PnbVbyx e 031407.D3gVVyZh. Corrigido somente o dublê antes da prova comportamental.

| R249 | Antes | Green | Refactor |
|---|---|---|---|
| IOC1 | 031416.UiKLs9tj vermelho, uma aquisição antes de write_read | 031455.HnphxFc3 | 031516.y86DEwHD |
| IOC2 | 031417.i79kJLS3 verde | 031457.p8AJ6eOd | 031518.4PmNpZ3k |
| IOC3 | 031417.z7RjVWnF verde | 031457.dcuxoNde | 031519.7G0ULf8A |
| IOC4 | 031407.5KKUFMKU vermelho, sem fachada | 031457.vGlGHb5G | 031519.D8xgp165 |

O teste de estrutura também verifica a classificação única das sete constantes de operação. IPC, saída de thread e operação desconhecida fazem zero aquisições externas à cópia. A versão usa uma verificação e a contagem duas, incluindo a negativa de revogação antes da escrita. HIDL não alcançou o domínio. Ajustadas apenas as origens das montagens SUB1–3 e FE4, verdes em 031519.x1FKAuOW, 031519.i4EFy42U, 031520.P2ZE8ltQ e 031520.5cUfpbM8.
