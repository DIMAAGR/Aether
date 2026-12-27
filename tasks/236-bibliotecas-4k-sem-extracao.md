# AET-236 — Bibliotecas de 4 KiB em app que não as extrai

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-061

**Objetivo.** Abrir apps com `extractNativeLibs=false` cujas bibliotecas foram feitas para 4 KiB.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md#11-o-que-nos-trava-hoje). [Evidências](evidencias/231/README.md).

**Hoje.** `copied_libraries` recusa se alguma biblioteca não estiver alinhada a 16 KiB no APK. O exame estático diz “compatível” e a preparação falha depois. No Drive original, as sete bibliotecas ARM64 estão nesse caso.

**O que o Android faz.** Em `NativeLibraryHelper.copyFileIfChanged`, com páginas de 16 KiB e sem extração pedida:

| Biblioteca no APK | Android 15 r1 | Android 16 r1 |
| --- | --- | --- |
| Sem compressão, alinhada a 16 KiB | Usa no APK | Usa no APK |
| Sem compressão, alinhada só a 4 KiB | Recusa a instalação | Extrai essa biblioteca |
| Comprimida, ou fora de 4 KiB | Recusa | Recusa |

**Escolha.** Seguir o Android 16, com o compatível de 16 KiB que ele criou para esses apps. O APK não muda. A extração resolve o lugar da biblioteca, não o formato dela: uma feita para 4 KiB por dentro ainda depende do ADR 109.

**Limite.** `android:pageSizeCompat="disabled"`, com que um app do Android 16 pede a recusa, ainda não é lido.

## O que falta: carregar, não só colocar no disco

**Resolvido em 27/12/2026**, no laboratório ([evidência](evidencias/236/README.md)). O Drive parava ao carregar o Cronet do microG, por duas lacunas:

1. **Pasta nativa de outro app.** `createPackageContext` aponta para `lib/arm64` do microG, que a sessão do Drive não monta.
2. **ELF de 4 KiB no linker convidado.** O `linker64` do Android 15 recusa `p_align` menor que a página. O [ADR 109](../docs/decisions/decisoes.md#adr-109--separação-entre-admissão-de-apk-e-compatibilidade-de-elf-4-kib-sob-wx) aprovou a carga em três fases sem `RWX`, provada só no carregador em Rust.

| Biblioteca | Página de 16 KiB com código e dados | Pela regra do ADR 109 |
| --- | ---: | --- |
| `libcronet`, `libconscrypt_gmscore_jni`, `libmapbox-gl` | 1 cada, só com `RELRO` | Compatível, as duas primeiras carregadas |
| `libc++_shared`, `libimage_processing_util_jni` do microG | 0 | Compatível |
| Drive: `libdocscanner_image`, `libframesequence` | conflito | Recusada |
| Drive: as outras cinco | nenhuma em conflito | Compatível |

## Trabalho

- Ler o que o Android faz nesse caso com páginas de 16 KiB, no 15 r1 e nas versões seguintes.
- Classificar cada biblioteca do Drive pela regra W^X do ADR 109.
- Avaliar a extração compatível, sem alterar o APK, com o caminho que o app enxerga.
- Fazer o exame estático repetir a decisão da preparação.

## Critérios

- [ ] Fixture própria com biblioteca de 4 KiB sem extração, aceita e recusada pela regra W^X.
- [ ] Exame e preparação dão a mesma resposta.
- [x] O APK instalado não muda. O digest dele é conferido a cada sessão.
- [x] Biblioteca de 4 KiB carregada pelo linker convidado, sem página `RWX`, e a mista com dado mutável recusada.
- [ ] App carrega biblioteca de outro app visível (visto no Drive), e não a de um app oculto (falta executar).
- [x] O Drive original abre e lista os arquivos da conta.
- [ ] Exposição no Aether Settings avaliada: o motivo aparece no detalhe do app.

## Risco e reversão

O app pode depender do caminho dentro do APK. Reversão: recusar com o motivo.
