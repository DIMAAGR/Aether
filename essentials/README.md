# Essenciais

Insumos locais que o Aether precisa para compilar, testar e abrir apps. Só este arquivo é versionado. O resto fica neste Mac, porque pesa muito e parte vem do AOSP ou de APKs de terceiros.

| Pasta | O que guarda | Nome antigo em `target/differential` |
| --- | --- | --- |
| `android/` | Código do AOSP por tag, UAPI do Binder e propriedades capturadas | `aet-029` |
| `android/aosp-profile/<sha256>/` | Imagens SYSTEM e PRODUCT, inclusive `system/framework/framework-res.apk` da SYSTEM | `target/m05-aosp-profile` |
| `android/window-manager/layer-profile/` | Perfil gráfico completo | `target/m05-window-manager/layer-profile` |
| `android/media/`, `android/ndk/`, `android/modules/` | Bibliotecas e extensão do SDK | `target/m05-media`, `target/m05-ndk`, `target/m07-modules` |
| `android/runtime/` | Seis bibliotecas nativas conferidas com `src/subsystems/android/runtime/profile.rs` | `target/android-runtime` |
| `android/store/{sha256,apex}/` | Objetos por digest e imagens APEX instalados | `target/store/{sha256,apex}` |
| `apps/` | Apps instalados pelo laboratório (`installed-<pacote>`) e APKs externos | `installed-*`, `external` |
| `art/` | ART, bibliotecas do sistema e o heap alto | `art` |
| `assets/` | Assets do framework e relógio | `aet-030-alarm-upstream` |
| `bionic/` | Bibliotecas Bionic de referência | `bionic` |
| `graphics/` | Driver EGL e GLES do convidado, provedor ANGLE e mapeador de buffers | `target/m05-gles` e `target/m05-mapper` |
| `host-tools/` | Ferramentas APEX compiladas para o Mac | `aet-030-apex-host-tools-clean` |
| `flutter/` | Bibliotecas `androidx` e Kotlin da fixture Flutter, refeitas por `tests/fixtures/flutter-counter/fetch.sh` | novo |
| `framework/` | DEX e bibliotecas de integração com o framework | `framework-probe` |
| `probes/` | Fixtures e provas compiladas: `visual`, `managed`, `clock`, `socketpair`, `network-stats`, `graphics-*` | `visual-probes`, `managed-probes`, `aet-019` e os demais |
| `properties/` | Áreas de propriedades do Android | `aet-030-storage` |
| `references/` | Capturas de referência, inclusive do Binder, e o volume danificado do Counter (`counter-recovery`). `counter-packages` guarda os registros do PackageManager do Counter que os testes de comparação leem | `references`, `binder-reference`, `broken-20261218-*` |
| `session-tools/` | Provas nativas da sessão | `aet-030` |
| `microg-0.3.19/` | APKs oficiais do microG Services e Companion, só para o laboratório | novo |
| `webview-ps16k/` | WebView e Trichrome do Google, da imagem local do SDK. Não redistribuir | novo |
| `volumes/` | Volume provisionado da suíte M05, com o mesmo nome | `m05-close-b` |

Não apagar. `cargo clean` não alcança esta pasta. Nenhum worker lê `apps/`: o perfil de isolamento nega. Resultado de teste vai para `target/differential`, com limite de dez.
