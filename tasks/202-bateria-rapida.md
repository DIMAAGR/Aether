# AET-202 — Bateria rápida com apps próprios

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-154

**Origem.** Ideia do mantenedor em 23/12/2026: apps próprios em Kotlin ou Java, C++ e Flutter que exercitem tudo, para não repetir os apps reais a cada versão.

## Proposta

Dois apps, ampliando as fixtures que já existem em `tests/fixtures`:

1. Um app em Kotlin com uma parte em C++ dentro. Java e JNI trocam dados, como nos apps reais.
2. O app Flutter da [AET-183](183-apps-flutter.md), que usa outro motor.

O mantenedor sugeriu dois em C++ e um em Java. Um segundo app em C++ entra se houver contrato que o primeiro não alcance, como `NativeActivity`.

A bateria rápida roda a cada versão. Os apps reais rodam no fim do marco, porque encontram o que não foi previsto.

## Critérios de aceite

- [ ] Cada tela cobre um contrato e escreve um resultado conferível: toque, teclado, seleção de texto, área de transferência, redimensionar, tema, idioma, arquivos, permissões, avisos, serviços, banco de dados, GLES e JNI.
- [ ] O mesmo APK roda no Android 15 de referência, e as diferenças aparecem por caso.
- [ ] Cada grupo tem uma recusa esperada e uma falha provocada que a bateria acusa.
- [ ] Reabrir o app confere os dados salvos.
- [ ] Um defeito já corrigido, recolocado de propósito, reprova a bateria.
- [ ] A bateria inteira termina em até 5 minutos no Mac de 8 GB, com um comando da CLI.
- [ ] Tabela com os contratos dos 14 apps do M07 que ela cobre e os que não cobre.
