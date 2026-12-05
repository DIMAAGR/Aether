# AET-063 — Registrar proveniência dos componentes integrados

**Estado** — Concluída para os cortes G2 e G3 e as dependências Rust do host.

**Dependências** — [AET-004](004-referencia-android-16k.md).

## Entrega

Comprovar a origem do primeiro conjunto upstream realmente integrado e manter o registro conforme o recorte crescer.

## Critérios de conclusão

- [x] Registrar componente, revisão, variante, hash, licença, avisos e patches locais.
- [x] Repetir a captura dos binários originais e o build da prova de heap alto. Vincular os resultados ao grafo.

## Resultado

A recaptura reproduziu o conjunto ART/libcore de 62 entradas, incluindo o DEX próprio e a configuração do linker, e o diferencial revalidou o Bionic original. O verificador conferiu 11 entradas de pacotes e avisos da referência e os 12 arquivos `.crate` do `Cargo.lock`. O `original_apex` comprimido no CAPEX tem o mesmo SHA-256 da APEX ART ativa descomprimida. Os avisos de ART, Runtime, i18n, StatsD e sistema foram preservados no diretório local de evidência. [Registro de componentes](../docs/compatibility/proveniencia-upstream.md) · [Lock de pacotes e avisos](../tests/differential/upstream-notices.lock)

A reconstrução do componente ELF de heap alto validou sete arquivos de fonte e aplicou os três patches registrados. O ELF repetiu o SHA-256 `fb513b7b6c994c9a6567c0646ae118bf018a2e5e7114a1969641a06d71f942de` e retornou `42` nos dois ambientes. O registro da APEX completa será atualizado quando a AET-023 tiver um payload auditado. [Evidência](evidencias/063-proveniencia.txt) · [Grafo](../docs/compatibility/componentes.md)

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)
