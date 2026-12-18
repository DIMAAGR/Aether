# AET-153 — Queda do SystemServer em `MediaPlayer.native_setup`

**Estado:** aberta, só registro. Achado durante as medidas da [AET-152](152-latencia-de-interacao.md#build-49--lote-1-apresentação). Bloqueia sessões longas de forma esporádica.

## Fato observado (18/12/2026, build 49 com `counter-audit`)

- **Sessão:** lote `target/differential/suites/aet118/20261218-192510-0f914b3171`, fixado com `.keep`. Counter com 30 cliques, interrompido no 18º.
- **Erro** (`managed.stderr`, thread 20 do SystemServer, a `BackgroundThread`): `JNI DETECTED ERROR IN APPLICATION: fid == null in call to GetLongField from void android.media.MediaPlayer.native_setup(java.lang.Object, android.os.Parcel, int)`.
- **Syscall:** logo depois, a camada Linux recusou a syscall 121 (`sched_getparam` no ARM64) como fora do contrato. O SystemServer parou, e o executor registrou `storage.revoked` e `SystemServer did not survive installation`.
- **Momento:** 12,7 s depois do início do SystemServer reaproveitado. A mesma thread repetia `StorageManagerService: storaged not found; trying again` a cada segundo.
- **Frequência:** 1 em 25 sessões de clique do dia. Nenhuma ocorrência anterior nos lotes guardados.

## Leitura e hipóteses

- **Contrato:** o perfil de áudio do M05 não autoriza reprodução (ADR do áudio em [decisoes.md](../docs/decisions/decisoes.md)). Um `MediaPlayer` no SystemServer está fora do contrato.
- **Hipótese H1** (a demonstrar): `fid == null` indica que `MediaPlayer.native_init` não preencheu `fields.context`. A classe teria sido inicializada sem o JNI correspondente.
- **Hipótese H2:** um serviço do SystemServer agendado na `BackgroundThread` cria o player. Candidatos a conferir: efeitos sonoros, notificação e USB.
- **Questão aberta:** a syscall 121 vem do caminho de aborto do ART ou do próprio `MediaPlayer`.

## Próximas ações

1. Ler no AOSP r1 quem cria `MediaPlayer` na `BackgroundThread` do SystemServer, e o `native_init` do `libmedia_jni`.
2. Repetir sessões longas com o mesmo perfil para medir a frequência.
3. Decidir entre recusar o caminho com erro Android coerente e admiti-lo, com controle negativo. Sem implementação antes disso.
