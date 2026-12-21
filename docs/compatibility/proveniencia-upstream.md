# Proveniência dos componentes upstream

O registro cobre as provas G2 e G3 do grafo e as dependências Rust travadas do host. Para os binários da referência, a identidade é a build Android, a versão do pacote, o caminho e o SHA-256. Para o componente compilado em fonte, a identidade inclui o manifesto AOSP, os arquivos de origem, os patches e a toolchain. A correspondência exata entre os commits AOSP de estudo e os binários Google capturados permanece indeterminada. [Grafo](componentes.md) · [AET-063](../../tasks/063-proveniencia-upstream.md) · [Manifesto AOSP r1](https://android.googlesource.com/platform/manifest/+/2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4/default.xml)

## Android de referência e binários adotados

A referência é Android 15 ARM64 de 16 KiB, imagem Google APIs revisão 5, build `AE3A.240806.043/12960925`, com kernel Linux 6.6.30. A captura preserva os bytes originais. TLS, x18 e syscalls têm adaptação localizada em memória somente nos ELF auditados. O [lock da imagem](../../tests/differential/reference.lock) fixa a origem e os hashes do sistema. Os locks [Bionic](../../tests/differential/bionic.lock) e [ART/libcore](../../tests/differential/art.lock) registram os hashes dos arquivos consumidos e o [lock dos avisos](../../tests/differential/upstream-notices.lock) fixa as APEX e seus avisos empacotados. [ADR 013](../decisions/decisoes.md#adr-013--x18-auditado-e-sinais-no-processo-de-prova) · [ADR 014](../decisions/decisoes.md#adr-014--mediação-localizada-de-syscalls-linux)

| Componente e variante | Identidade e uso | Licenças e avisos |
| --- | --- | --- |
| Runtime `com.android.runtime`, versão 1 | `linker64`, `libc`, `libdl`, `libm` e `libdl_android` do Android fixado. Fornece o bootstrap G2 e o linker de G3. | Aviso agregado em `assets/NOTICE.html.gz` da APEX. No Bionic r1, o linker declara BSD, `libdl` Apache-2.0, `libm` Apache-2.0/BSD/MIT e `libc` também ISC e materiais com avisos próprios. Os `NOTICE` de `apex`, `linker`, `libc`, `libdl` e `libm` estão no arquivo pinado de fonte. [Bionic r1](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/) |
| ART `com.android.art`, versão 352090000 | `dalvikvm64`, `libart.so` e bibliotecas do mesmo pacote. Instalado de `com.google.android.art.capex`. O SHA-256 do `original_apex` coincide com o da APEX ativa descomprimida. | Aviso agregado em `assets/NOTICE.html.gz`. A fonte ART r1 declara Apache-2.0 e BSD, com `NOTICE` na raiz. [Licenças no ART r1](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/Android.bp#8) |
| Libcore e boot class path | `core-oj.jar` e `core-libart.jar` da APEX ART, junto de `okhttp`, `bouncycastle` e `apache-xml`. A execução usa também `core-icu4j.jar` da APEX i18n. | Avisos nos pacotes que fornecem os JARs. O `Android.bp` da libcore r1 declara, entre outras, Apache-2.0, BSD, MIT e GPL-2.0 com exceção Classpath. O projeto inclui `LICENSE`, `NOTICE` e `ojluni/src/main/NOTICE`. [Libcore r1](https://android.googlesource.com/platform/libcore/+/a996d969fdd17c6707b84544e5d1c35e0c25b5cb/Android.bp#40) |
| i18n `com.android.i18n`, versão 1, e StatsD `com.android.os.statsd`, versão 352090000 | JAR, bibliotecas e dados ICU da i18n. `libstatspull.so` e `libstatssocket.so` do pacote de fábrica `com.google.android.os.statsd.apex`. | Avisos agregados separados em `assets/NOTICE.html.gz` de cada APEX. ICU mantém licença e avisos próprios na fonte. [ICU r1](https://android.googlesource.com/platform/external/icu/+/refs/tags/android-15.0.0_r1/) |
| Dependências de `/system` | `libc++`, `libnetd_client` e as demais auxiliares ELF listadas nos locks. Arquivos do namespace e propriedades são recursos da mesma imagem. | `/system/etc/NOTICE.xml.gz` preserva os avisos do sistema, incluindo entradas para `libnetd_client` e `libbinder`. A cobertura por caminho varia. Para `libc++`, consultar a licença upstream e manter a identidade binária no lock. [netd r1](https://android.googlesource.com/platform/system/netd/+/64479c7af50461a48ed0cc2cc0c42b6d9a3ac131/NOTICE) · [libc++ r1](https://android.googlesource.com/platform/external/libcxx/+/2f319446c4928d735acca37bb442caefb0d77c5b/LICENSE.TXT) |

Os arquivos do Android de referência e os textos de aviso capturados ficam em `target/differential`. O lock guarda caminhos e hashes. Os avisos de cada pacote são preservados integralmente na captura local, inclusive quando agregam componentes com licenças distintas.

## Fonte AOSP e componente de heap alto

AET-169 G11.7 · [services/manifest_services.xml](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/manifest_services.xml) de frameworks/base r1, Apache-2.0, SHA-256 1cc967419383644430ca4ceb4d9ae2062773e0ccb96e6ee6c6680bb3ed61ab2f. O [fragmento de altitude](../../tests/fixtures/system-server/altitude-framework-manifest.xml) mantém o primeiro HAL v2 e omite o de vibração.

AET-169 G10.3ad · Android 15 r1, frameworks/base, Apache-2.0. [Virtual.kcm](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/data/keyboards/Virtual.kcm) fixado em [keyboard-assets.lock](../../tests/differential/keyboard-assets.lock) e [KeyEvent.java](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/KeyEvent.java) fixado por SHA-256 no [gerador](../../tests/differential/virtual_keyboard.py). Executar python3 tests/differential/virtual_keyboard.py KeyEvent.java Virtual.kcm para conferir, com --write para atualizar a tabela tipada em facades/virtual_keys.rs. Aviso original preservado. Sem biblioteca Android adicional.

O [lock de fontes](../../tests/fixtures/dex-probe/art_high_heap/sources.lock) fixa os sete commits e os SHA-256 dos arquivos Gitiles. `art-reference-component.sh` reextrai os arquivos num diretório temporário, aplica a série e compila a prova Android ARM64 com NDK r28c (`28.2.13676358`). Os tipos de referências e o alocador da arena vêm da árvore adaptada. O ELF da prova tem SHA-256 `fb513b7b6c994c9a6567c0646ae118bf018a2e5e7114a1969641a06d71f942de`. O mesmo arquivo retorna `42` via Bionic original nos dois ambientes. [Build e escopo](../../tests/fixtures/dex-probe/art_high_heap/README.md) · [Prova do componente](../../tasks/evidencias/023-art-high-heap-component.txt)

| Projeto da fonte | Uso e registro de licença |
| --- | --- |
| `art` (`bebbc3c`) | Referências comprimidas, arena e perfil interpretado. `Android.bp` declara Apache-2.0 e BSD, com `NOTICE`. É o projeto que recebe a série local. [ART e avisos](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/NOTICE) |
| `bionic` (`361ba86`) | Headers privados usados na compilação da prova. Licenças por módulo e avisos descritos acima. [Bionic r1](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/) |
| `system/libbase` (`68f963c`) | Headers de suporte. `Android.bp` declara Apache-2.0 e BSD. O arquivo traz `NOTICE`. [libbase e avisos](https://android.googlesource.com/platform/system/libbase/+/68f963c62f7fddc70c34df141d943ae0f7631020/NOTICE) |
| `external/fmtlib` (`360e74b`) | Headers de formatação. A licença principal é MIT, e o módulo declara também BSD, CC0-1.0 e PSF-2.0. O arquivo traz `LICENSE` e `NOTICE`. [fmtlib r1](https://android.googlesource.com/platform/external/fmtlib/+/360e74bb8ec766ee05e5c4e8956c811391e3e9e5/) |
| `external/tinyxml2` (`d3f5ba7`) | Headers XML. O módulo declara Zlib, BSD e MIT e aponta para `LICENSE.txt`. A licença GPL da documentação tem alvo próprio no Soong. [tinyxml2 r1](https://android.googlesource.com/platform/external/tinyxml2/+/d3f5ba7b82e0f97c06dc8eca7048cd5098323c2f/Android.bp) |
| `external/dlmalloc` (`f18b9ad`) | Insumo da configuração de heap. `MODULE_LICENSE_PUBLIC_DOMAIN` e `NOTICE`. [dlmalloc r1](https://android.googlesource.com/platform/external/dlmalloc/+/f18b9ade29f2be5126c85918c2354f1e09735220/NOTICE) |
| `libnativehelper` (`3ca43df`) | Headers JNI da checagem do ART. Apache-2.0 e `NOTICE`. [libnativehelper r1](https://android.googlesource.com/platform/libnativehelper/+/3ca43dfe2bf4613852df0303531fa8ecf4b7063c/NOTICE) |

Os patches introduzidos em `74002ec` estão junto ao [build](../../tests/fixtures/dex-probe/art_high_heap/README.md). `0001-reference-layout.patch` muda o codec de referências, `0002-owned-arena.patch` define a propriedade da reserva e `0003-interpreted-profile.patch` seleciona o recorte interpretado. Os hashes dos patches estão na evidência desta tarefa. A compilação de sintaxe inclui unidades do runtime. O componente ELF comprova a arena e o codec em execução. [Evidência AET-063](../../tasks/evidencias/063-proveniencia.txt)

A APEX experimental de 233 projetos tem SHA-256 `b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943`. O manifesto resolvido, assinatura, árvore AVB, patches e ELFs foram auditados. Os três scripts que diferem da receita atual foram recuperados do checkpoint do Drive, com hashes iguais ao relatório do export. [Auditoria da APEX](../../tasks/evidencias/023-art-high-heap-apex.txt) · [Receita exata](../../tasks/evidencias/023-art-procfs-threads.txt)

A recompilação incremental com o patch 0004 gerou a APEX `d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d`. Ela tem a mesma identidade de fontes, manifesto e seleção, e a identidade dos insumos é `04bbade5…`. A auditoria local comparou os dois payloads pelo mesmo método. Só `lib64/libart.so` (`77b129f6…`) e `lib/libart.so` mudaram. Na ARM64, a única função alterada é o construtor de `DiscontinuousSpace`. Na ARM32, mudaram só o build-id e imediatos de número de linha. A APEX `b86ebeae…` continua admitida, com seu inventário próprio. [Escopo e proveniência](../../tasks/evidencias/023-apex-0004.txt)

## Rust e ferramentas

O [Cargo.lock](../../Cargo.lock) fixa as revisões publicadas e os checksums de 12 crates diretas e transitivas do host. A verificação lê as licenças declaradas e os arquivos `LICENSE*` dos próprios tarballs com SHA-256 conferido. `libc 0.2.191` e `sha2 0.11.0` declaram MIT ou Apache-2.0. `miniz_oxide 0.9.1` também oferece Zlib, e `adler2 2.0.1` também oferece 0BSD. O relatório detalha a declaração e os avisos dos 12 pacotes. O NDK r28c fornece `NOTICE` e `NOTICE.toolchain`, e o Android SDK Build-Tools 36.1.0 fornece `NOTICE.txt` no diretório da ferramenta. [Verificador](../../tests/differential/upstream-provenance.py)

## Reprodução

```sh
tests/differential/reference.sh start
tests/differential/art-reference.sh
python3 tests/differential/art-assets.py
tests/differential/run.sh --no-start entry_bionic
tests/differential/art-reference-component.sh
cargo fetch --locked
python3 tests/differential/upstream-provenance.py
tests/verify.sh --android
```

A captura da imagem reproduz os bytes adotados por extração conferida pelos locks. A reconstrução do componente usa as fontes e os patches pinados. O verificador de proveniência confere os pacotes de origem, exporta os cinco avisos comprimidos e verifica os arquivos do Cargo, com resultados distintos da execução do runtime. [Registro da execução](../../tasks/evidencias/063-proveniencia.txt)

## Perfil de pacotes da AET-030

| Fonte e revisão | Uso na composição |
| --- | --- |
| AOSP frameworks/base, build/release e system/sepolicy, android-15.0.0_r1 | SELECTIVE_REUSE. AAPT2 compila os módulos framework-res e ExtShared, com recursos remotos, assets, classe Java e manifestos upstream. A receita preserva os NOTICE dos módulos e executa insertkeys.py da revisão sobre a política MAC da plataforma. Os artefatos locais têm certificados específicos do checkout. [Receita](../../tests/fixtures/aosp-profile/README.md) |
| AIM, 2f3f43ae687909eeabd3b721e4af608b0a50ee33, Apache-2.0 | ARCHITECTURAL_REFERENCE. O scanner separa origem física, assinatura e estado persistido. O facade de PackageManager delega decisões a um dono nativo. O Aether precisa que o PackageManager original resolva os titulares no boot. [Projeto e provas](https://github.com/hahnlee/aim/blob/2f3f43ae687909eeabd3b721e4af608b0a50ee33/docs/m4-packagemanager.md) |
| ATL, b87f0455fda749b8138eba52dee45e0105861656, GPLv3 | A implementação de PackageInstaller consultada devolve uma lista vazia de sessões e registra callbacks sem ação. Esse recorte atende outra superfície de API. [Fonte](https://gitlab.com/android_translation_layer/android_translation_layer/-/blob/b87f0455fda749b8138eba52dee45e0105861656/src/api-impl/android/content/pm/PackageInstaller.java) |
| apklayer, e08d73fffb8a97abb421055e56e326d72aa40e1c, AGPL-3.0-or-later | ARCHITECTURAL_REFERENCE. O adaptador consulta ou cria sessões pelo HubClient da instância. Esse caminho depende do hub e não fornece o APK privilegiado que o resolvedor AOSP exige. [Adaptador](https://github.com/erfanoabdi/apklayer/blob/e08d73fffb8a97abb421055e56e326d72aa40e1c/runtime/host/java/apklayer/host/ShadowHostPackageInstaller.java) |

Os três projetos de compatibilidade serviram como referências de implementação. O perfil experimental usa o código e os artefatos públicos dos módulos AOSP selecionados. Os locks e APKs do oráculo continuam identificando a imagem Google original. [Decisão e limites](../decisions/decisoes.md#adr-025--autoridade-experimental-das-fixtures-aosp)

PackageInstaller é uma adaptação seletiva da receita Soong para o host. O código da aplicação e os três pacotes de flags vêm da revisão r1. O frontend Gradle seleciona as variantes de recursos do produto default e preserva os locales. O grafo Maven é fixado por SHA-256. A comparação do manifesto mostrou a adição de androidx.startup.InitializationProvider privado e da permissão DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION do próprio pacote. A política de system continua vindo integralmente do AOSP. As saídas ficam em target. [PackageInstaller e licença](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/packages/PackageInstaller/) · [Allowlist original](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/data/etc/privapp-permissions-platform.xml)
