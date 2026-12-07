# AET-031 — Conferir o ciclo de vida da Activity sem janela

**Estado** — Planejada.  
**Dependências** — [AET-030](030-inicializacao-sessao.md).

## Entrega

Provar lançamento e callbacks da Activity antes da integração gráfica.

## Critérios de conclusão

- [ ] Comparar callbacks relevantes e retorno da fixture com o Android de referência.
- [ ] Registrar divergências de framework, recursos ou serviços e identificar sua origem.
- [ ] Usar o APK e os eventos da AET-027 para comparar contexto, recursos, entrega de Intent, callbacks, finish e encerramento. A prova headless deve exercitar os contratos de sessão e registrar a resposta das dependências visuais e de serviço requeridas pelo framework. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## Preparação do bootstrap do framework

O APK original da AET-027 foi inspecionado com o SHA-256 da fixture e manteve `dev.aether.activityprobe.ProbeActivity` como componente explícito. A referência de 16 KiB forneceu o `app_process64`, a configuração do linker e os primeiros artefatos do framework, com hashes conferidos na origem e no host.

O worker recebeu o `app_process64` original, com W^X verificado, e solicitou `android.app.ActivityThread` em modo interpretado. A configuração de namespaces do Android depende da existência do diretório convidado `/system/bin`. Com a projeção desse diretório e o arquivo original do linker, o carregamento avançou além de `libnativeloader.so` e parou ao buscar `libharfbuzz_ng.so`, requerida por `libandroid_runtime.so`. Depois de publicar o HarfBuzz original, o linker chegou a `libminikin.so`, outra dependência de `libandroid_runtime.so`. Com Minikin, AndroidFW e JPEG originais, a próxima dependência reportada foi `android.database.sqlite-aconfig-cc.so`. Esses erros precedem a entrada em Java e qualquer callback da Activity. [Reprodução](../tests/differential/README.md#bootstrap-do-framework-android) · [Manifesto de evidências](evidencias/028-029-framework.tsv)
