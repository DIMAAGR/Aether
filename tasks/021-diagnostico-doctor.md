# AET-021 — Distinguir inspeção estática de execução no diagnóstico

**Estado** — Concluída no perfil de diagnóstico estático do M03.

**Dependências** — [AET-003](003-validacao-cli.md), [AET-020](020-inventario-apk.md).

## Entrega

Evoluir os diagnósticos da CLI para um fluxo de inspeção como aether doctor.

## Critérios de conclusão

- [x] Reportar condição verificada, incompatível e indeterminada, com evidência e status de saída.
- [x] Confirmar que a saída estática não indica execução e que falhas observadas trazem fase, símbolo ou contrato quando disponível.

## Resultado

`aether doctor <app.apk>` confere a página Darwin, a estrutura do APK, o cabeçalho e Adler-32 dos DEX e a ABI e os program headers do ELF em `lib/arm64-v8a`. O diagnóstico usa o mesmo orçamento de leitura do inventário e o validador ELF existente. O SHA-256 identifica o APK analisado. Assinatura criptográfica, resolução dinâmica, execução DEX e demais comportamentos do runtime ficam indeterminados nessa inspeção. [Composição](../src/core/app/doctor.rs) · [CLI](../src/interfaces/cli/doctor.rs)

| Condição | Exemplo |
| --- | --- |
| Verificada | Estrutura ZIP aceita, cabeçalho DEX e Adler-32 conferidos, ELF reportado como AArch64 com `PT_LOAD` compatíveis com 16 KiB. |
| Incompatível | ZIP ou DEX inválido, ABI diferente de AArch64, `p_align` de 4 KiB ou ausência de bibliotecas arm64-v8a num APK que declara código nativo para outra ABI. |
| Indeterminada | Assinatura, execução do aplicativo ou recurso de ELF que o validador estático ainda não cobre. |

O código é 3 diante de uma condição incompatível e 7 quando a compatibilidade permanece indeterminada depois da inspeção. Erro de uso retorna 2 e falha de leitura retorna 4. A verificação do APK termina em 7 mesmo quando todas as verificações estáticas passam. Para a fixture, a execução nativa pode ser exercitada separadamente com `aether probe`.

### Verificação

Em macOS ARM64, com a fixture `probe.apk` do Android SDK registrada na AET-020, o `doctor` exibiu verificações do APK, do DEX 039 e de três `PT_LOAD` para páginas de 16 KiB e informou execução indeterminada. O comando `probe` sobre o mesmo APK retornou 42. Os controles usaram um ZIP truncado, uma biblioteca inválida, uma biblioteca de ABI declarada x86_64, um ELF x86-64 em diretório arm64-v8a, o ELF de 4 KiB da baseline, um DEX corrompido e um arquivo inexistente. A suíte de execução do `probe` conserva a rejeição por símbolo ausente e a falha por alinhamento antes do mapeamento. [Testes do doctor](../tests/doctor.rs) · [Testes do probe](../tests/probe.rs)

[Referência de escopo](../docs/research/art.md#ordem-das-provas)
