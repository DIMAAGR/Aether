# Reuso do Colab da APEX 0004

O inventário de 8 de dezembro de 2026 usa as listagens do Drive e o conteúdo de complete, parts.sha256, checkpoint.json, manifest.resolved.xml, selection.xml, sha256.txt e das métricas de build e grafo. Os hashes dos índices e dos dois manifestos conferiram. A receita de restauração verifica os bytes de cada parte no Colab. A leitura dos metadados no Mac não verificou os cerca de 37 GiB de payload. [Pasta do projeto no Drive](https://drive.google.com/drive/folders/1QN3V8F_Q1-vM4SKPCOgCre1TOQiodZaY)

| Insumo confirmado no Drive | Reaproveitamento |
| --- | --- |
| sources-20261205T122707Z-hkva0M, receita b19f0c30…, 17 partes, 35.454.825.254 bytes comprimidos | Checkout, Git e fontes do export. O manifesto resolvido do artefato contém 235 caminhos, incluindo Soong, Blueprint, Make, build/release, Clang Linux, JDK 21, SDK, runtime, Bionic, ART e libcore. |
| out-20261206T175637Z-V809Zj, receita 04bbade5…, 3 partes, 4.673.671.822 bytes comprimidos | Restaurar no mesmo /content/aether-art-r1/aosp/out. Inclui saídas da execução 0004. O Ninja decide ação a ação após atualizar o grafo. A métrica do workspace anterior registrou 9.299.596 KiB em out e 14.888.488 KiB em .repo. |
| artifacts-20261206T180034Z-hyIiIp | APEX ART de 42.332.160 bytes, SHA-256 d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d. Preservar a variante já validada. |
| metrics/build-20261206T175415Z.json e grafo correspondente | A mudança 0003 → 0004 levou 141,7 s e acrescentou 80 linhas ao .ninja_log. O coletor identificou três ações nas mensagens de progresso e 43 saídas com mtime na janela. O grafo levou 62 s. Esses números descrevem o ART. A quantidade de ações para os aplicativos depende do plano da nova execução. |

**Escopo incremental.** Os 235 projetos persistidos permanecem nas mesmas revisões. A primeira execução acrescentou 16 caminhos da tag r1, agrupados pelos componentes Permission, ExtServices e AdServices, suas dependências Java/JNI e snapshots de SDK. O workspace restaurado contém 251 projetos. A seleção corrigida para um workspace novo acrescenta 15 caminhos. A resolução final de dependências pode apontar outro caminho. O comando sync aceita como argumento um caminho adicional da mesma tag. Os acréscimos anteriores permanecem registrados no workspace. [Lista e verificação](inputs.py)

**Trabalho novo.** O grafo deve produzir os APKs sem assinatura de PermissionController, ExtServices-tplus e SdkSandbox, além de SafetyCenterResources, declarado no mesmo APEX de permissões. Entre as dependências estão os geradores de stats/protos e aconfig, os recursos AndroidX e o código JNI do serviço de extensão. A receita consulta o caminho de dependência de cada APEX até seu intermediário sem assinatura. As ações já válidas são determinadas com ninja -n antes do build. O plano completo, a relação de projetos e os intermediários exportados permitem distinguir compilação, empacotamento e reuso na execução real. APEXes de distribuição, chaves Aether e concessões de permissões ficam fora desta etapa.

A receita usa a restauração e os controles de recursos da AET-024. Quando o workspace existente já possui fontes, out, manifesto e APEX válidos, a célula de restauração os reutiliza. Num runtime novo, restaura as duas partes do ambiente a partir dos checkpoints verificados. Uma falha de extração em OverlayFS requer a reconciliação de metadados documentada pela AET-024 antes de reutilizar aquele workspace. Nenhum clean integra a sequência. Os candidatos concluídos são publicados individualmente no Drive, junto com o manifesto resolvido e os hashes. O mesmo SSD mantém os intermediários Ninja entre chamadas. A perda do runtime antes da exportação pode exigir repetir as ações que existiam somente naquele SSD. [Restauração e incidente da AET-024](../../dex-probe/art_high_heap/COLAB.md)

O [notebook incremental](m05_packages.ipynb) usa runtime CPU Linux x86-64 e Drive montado. Inspecione a saída da célula de plano antes de executar a célula de build. No Mac, execute `python3 tests/fixtures/aosp-profile/colab/export.py inspect DIRETORIO --aapt2 "$ANDROID_HOME/build-tools/35.0.0/aapt2"` sobre cada candidato recebido. Essa inspeção confere estrutura, hashes e identidade declarada no manifesto por meio do AAPT2. Antes da assinatura, a admissão do novo módulo ainda requer revisão da origem, do manifesto, das permissões, da partição, das dependências e da autoridade prevista. A receita local de assinatura atual aceita somente os três pacotes já demonstrados.

## Retomada após o panic do fragmento Car

Em 8 de dezembro, o Colab confirmou a APEX 0004 e as 235 revisões originais mais 16 adicionais. O primeiro plano parou em `GenerateBuildActions`, antes de gerar o Ninja dos APKs. No r1, o fragmento automotivo declara uma única entrada, `car-frameworks-service-module`. A biblioteca pertence a `frameworks/opt/car/services/updatableServices`, ausente da seleção. O Soong procura a dependência direta com a tag de conteúdo, descarta o resultado da asserção de tipo e chama `BaseModuleName()` sobre uma interface nula. A exceção prevista para produtos sem Car só ocorre depois dessa chamada. [Log do Colab](https://drive.google.com/open?id=16sT0Y4AtWwMpa9svl2SNK0PxSVuA3oV4) · [Fragmento Car](https://android.googlesource.com/platform/packages/services/Car/+/refs/tags/android-15.0.0_r1/apex_car_framework/Android.bp#65) · [Biblioteca ausente](https://android.googlesource.com/platform/frameworks/opt/car/services/+/refs/tags/android-15.0.0_r1/updatableServices/Android.bp#16) · [Busca da dependência](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/classpath_fragment.go#103) · [Dereferência](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/dexpreopt_bootjars.go#733)

O único arquivo em `PermissionController/src` que importa `android.car` é `DrivingDecisionReminderService.kt`. Ele cria uma conexão assíncrona, obtém o gerenciador de restrições de condução, lê o estado, registra um listener e desconecta. A receita fornece o JAR público opcional do SDK 35 ao módulo de compilação `android.car-stubs`. O SHA-256 é `8413c2a04b0ba302d169660d5e32bdef62053e4f94b71a7cdf5d5117290b1c71`, idêntico ao do SDK 35 revisão 2 no Mac. A cópia em `prebuilts/sdk/29/public` carece do timeout e da sobrecarga usados. O recurso estático `car-ui-lib` continua vindo do AAR upstream já restaurado. Os outros três APKs conservam as definições originais. [Consumidor Kotlin](https://android.googlesource.com/platform/packages/modules/Permission/+/refs/tags/android-15.0.0_r1/PermissionController/src/com/android/permissioncontroller/auto/DrivingDecisionReminderService.kt) · [Dependências de compilação e recursos](https://android.googlesource.com/platform/packages/modules/Permission/+/refs/tags/android-15.0.0_r1/PermissionController/Android.bp#93) · [AAR upstream](https://android.googlesource.com/platform/prebuilts/sdk/+/refs/tags/android-15.0.0_r1/current/aaos-libs/Android.bp#464) · [JAR fixado](https://android.googlesource.com/platform/prebuilts/fullsdk/platforms/+/f40140c79226b1a491c5c76c12c532a3e688418e/android-35/optional/android.car.jar)

Em um workspace já sincronizado, `plan` confere o manifesto de 251 projetos e a revisão exata do checkout Car. A receita reutiliza o JAR do SDK local quando o hash confere ou baixa os 65.501 bytes da revisão fixada. Publica o JAR verificado e seu Blueprint juntos. Em `packages/services/Car`, o único arquivo criado é o marcador `.find-ignore` reconhecido pelo Finder do Soong. O checkout permanece disponível para outros perfis. Para voltar a um perfil que compila Car das fontes, retire o módulo local `aether_m05_car_sdk` e o marcador da receita antes de gerar o grafo desse perfil. Em uma sincronização nova, bastam 235 projetos originais e 15 adicionais para esta seleção inicial. [Finder upstream](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/ui/build/finder.go#49)

O modo apps-only do r1 ativa internamente a resolução tardia de dependências quando `TARGET_BUILD_APPS` está preenchido. Uma dependência ausente pode gerar uma regra Ninja `Error` mesmo que o dry run termine com zero. A receita verifica a lista de Blueprints descoberta, os caminhos dos três APEX até os quatro APKs e as regras de erro nos respectivos pré-requisitos transitivos. Confere também que o grafo do PermissionController contém tanto o JAR quanto o AAR. As falhas de dependência identificadas nas regras alcançáveis aparecem no log. A confirmação do plano corrigido depende da sua execução no SSD do Colab. [Configuração apps-only](https://android.googlesource.com/platform/build/+/refs/tags/android-15.0.0_r1/core/config.mk#560) · [Geração das regras de erro](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/android/module_context.go#345)

## SDK pré-compilado e poda de consumidores

Na mesma sessão, depois da correção do Car, o plano falhou mais 25 vezes. Cada falha levou a sincronizar mais um fornecedor, e o checkout chegou a 301 dos 1.425 projetos do r1. Os 235 originais mantiveram as revisões. A última análise parou num panic de `rule_builder` em `microdroid_gki-android14-6.1-pkvm_experimental_kernel_signed`, do Virtualization. Os logs e a cópia integral desse workspace estão em `MyDrive/Aether/m05-r1/retomada-20261208T195008Z`.

A causa comum está na configuração do produto. No r1, `module_common.mk` liga `UNBUNDLED_BUILD_SDKS_FROM_SOURCE` sempre que `frameworks/base/Android.bp` existe. A seleção inclui `frameworks/base` por SettingsLib e pelas declarações aconfig usadas pelo PermissionController. Com o SDK compilado a partir do fonte, `system_current` depende de `android_system_stubs_current`, que reúne os stubs de todos os módulos mainline. No plano de 19:31 UTC, o fechamento do PermissionController continha 69 regras de erro. As regras de stubs de sistema e module-lib listavam contribuições ausentes de IPsec, AppSearch, Bluetooth, MediaProvider, UWB, Wifi e de outros módulos mainline. Os projetos sincronizados para fornecer esses stubs trouxeram consumidores próprios que interrompem a análise inteira: o `pdl` do Bluetooth, o kernel do microdroid, as matrizes VINTF e os tipos HIDL. [Seletor do r1](https://android.googlesource.com/platform/build/+/refs/tags/android-15.0.0_r1/target/product/module_common.mk#33) · [config.mk](https://android.googlesource.com/platform/build/+/refs/tags/android-15.0.0_r1/core/config.mk#588) · [SdkSpec.UsePrebuilt](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/android/sdk_version.go#209)

**Produto local.** [`aether_m05_arm64`](product/aether_m05_arm64.mk) reproduz `module_common.mk` e `module_arm64.mk`, exceto por esse seletor, e mantém o dispositivo `module_arm64`. Em build unbundled, o `config.mk` do r1 define então `TARGET_BUILD_USE_PREBUILT_SDKS`, e o Soong resolve `system_current` em `prebuilts/sdk/current/system`. Esse é o comportamento do `tapas` upstream para aplicativos fora da imagem. A receita publica os dois makefiles em `device/aether/m05`, fora de qualquer projeto, confere a variável com `get_build_var` e registra no log e em cada candidato o SHA-256 do `android.jar` usado. O código-fonte dos quatro APKs, de SettingsLib e dos flags continua sendo compilado.

**Poda de consumidores.** O Soong analisa todo `Android.bp` encontrado, inclusive módulos que nenhum dos quatro APKs usa. Depois de cada análise com falha, [workspace.py](workspace.py) associa cada diagnóstico fatal a um diretório consumidor. Esse diretório pode ser o do arquivo Blueprint citado, o de um `Android.mk` citado pelo Kati ou o diretório que declara literalmente o módulo de um panic. A receita grava ali o marcador `.find-ignore` do Finder upstream e registra o diagnóstico em `m05-state/pruned.tsv`. A poda é recusada para os quatro diretórios de pacote e seus ancestrais, para a raiz de `frameworks/base`, para qualquer ponto de `build`, SettingsLib, `prebuilts/sdk` e as entradas Aether. Também são recusados diagnósticos sem arquivo, módulos ausentes ou declarados em mais de um diretório, makefiles incluídos, falhas sem diagnóstico reconhecido e timeouts. O limite é de 25 rodadas. A verificação de limpeza do checkout aceita somente os marcadores registrados com o conteúdo da receita. `workspace.py unprune` retira uma poda.

A poda não decide sozinha o que pode ficar de fora. A seleção em [inputs.py](inputs.py) continua exigindo que o fechamento Ninja de cada APK esteja livre de regras `Error` do Soong. Se uma poda remover o fornecedor de uma dependência real, o plano para e mostra o comando da regra. Os candidatos exportados registram produto, SHA-256 do SDK de sistema e diretórios podados. O seletor e o exportador também aceitam o diretório de hash de configuração que o r1 insere abaixo da variante, como em `android_common_apex30/e18b8e8d…/PermissionController-unsigned.apk`. Essa correção existia só como patch local no Colab.

**Alternativas e revisão.** Continuar sincronizando fornecedores não tinha limite visível: cada projeto acrescentou consumidores novos. Um checkout completo de 1.425 projetos dispensaria a poda, mas exige mais espaço do que os 124 GiB livres no SSD da sessão. Os APKs passam a ser compilados contra a API de sistema publicada em `prebuilts/sdk`, e não contra stubs gerados no mesmo build. Revise esta escolha se o SHA-256 registrado não corresponder ao SDK 35 da referência ou se a admissão de um APK revelar referência a API ausente nesse SDK.

No Mac, [check_recipe.py](check_recipe.py) exercitou a poda com as linhas dos logs do Colab, as recusas, a verificação de limpeza, a publicação do produto, a variante com hash e a proveniência exportada.

### Primeiros planos com o produto local

Em 8 de dezembro, no runtime com 301 projetos, a análise do Soong terminou com uma única poda, `packages/modules/Virtualization/microdroid`. O SHA-256 de `prebuilts/sdk/current/system/android.jar` foi `ec648d55442d0a4b465c129ce124200a6ca7ce25351beacb96047739114058e4`. O fechamento Ninja do PermissionController tinha três regras de erro. Os caminhos do Ninja mostraram a mesma origem para as três. O R8 do aplicativo recebe como `-libraryjars` os cabeçalhos de `framework-minus-apex`. Esses cabeçalhos exigem `perfetto_trace_javastream_protos`, o gerador do catálogo expresslog com `libgflags` e o `hidl-gen` com `libhwbinder_headers`. O Soong r1 acrescenta ao R8 os cabeçalhos de todas as `libs` transitivas das bibliotecas estáticas. [dex.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/dex.go#308)

Com `external/perfetto`, `external/gflags` e `system/libhwbinder`, o fechamento do PermissionController ficou sem regras de erro. O do ExtServices-tplus apresentou duas. `libtflite_static` precisa de FP16, eigen, gemmlowp e ruy, e `androidx.room_room-compiler` precisa de `kotlinpoet-javapoet`. A verificação parava no primeiro APK bloqueado. Agora ela lista as regras de erro dos quatro antes de falhar.

## Fechamento estático dos fornecedores

Cada plano revelava um fornecedor por análise. [closure.py](closure.py) lê os `Android.bp` dos 1.425 projetos do manifesto r1 e calcula de uma vez o fechamento dos quatro pacotes. `fetch` baixa por clone parcial somente a árvore e os arquivos `.bp` de cada projeto. Os 1.425 projetos ocuparam 65 MB. `closure` segue as propriedades de dependência, as referências `:modulo`, os caminhos absolutos de `include_dirs`, as variáveis herdadas e todos os ramos de `select()`, `soong_config` e arquitetura, exceto os de hosts diferentes de Linux glibc. Ele acrescenta as dependências implícitas do Soong: `framework` para `sdk_version` vazio, protobuf, aidl, aconfig, hidl-gen, launcher Python e runtime C++.

Algumas regras do Soong impedem que o fechamento inclua a implementação da plataforma inteira:

- Uma biblioteca nativa com `sdk_version` usa o stub do NDK.
- Uma variante de APEX usa os `stubs` das bibliotecas da plataforma.
- Um cliente compilado contra um SDK usa os stubs gerados de uma `java_sdk_library`, a partir das fontes e do classpath dela.
- Um cliente de `aidl_interface` usa apenas o backend pedido.
- Um prebuilt substitui o módulo de fonte ausente do checkout.
- O SDK Car público da receita substitui `packages/services/Car`.

O fechamento alcançou 905 módulos em 143 projetos. Em relação aos 250 projetos da seleção inicial, faltavam 42. Os oito fornecedores encontrados nos planos estão entre eles, com as mesmas cadeias de módulos que os caminhos do Ninja mostraram. O fechamento Ninja limpo do PermissionController na cópia de 301 projetos é compatível com os demais fornecedores que a leitura estática atribui a ele. A cópia não tem inventário local, então essa presença é uma inferência. A lista entrou em `CLOSURE`, em [inputs.py](inputs.py), e `sync` a acrescenta às adições.

A leitura estática não executa as regras escritas em Go. Catorze referências ficaram sem módulo correspondente. São nomes criados pelo próprio Soong, como `sdk_module-lib_current_*`, e referências de visibilidade. A verificação do fechamento Ninja continua sendo a autoridade. Uma regra de erro restante aparece no plano seguinte junto com as dos outros APKs. O caso sintético de `check_recipe.py` verifica a exclusão da implementação da biblioteca de SDK, da plataforma atrás do stub do NDK, do ramo Windows e dos testes. Para os contêineres APEX, o fechamento também segue `apps`, os fragmentos de classpath, `prebuilts`, `compat_configs`, `key` e as ferramentas de host das regras r1 de apex, hiddenapi, protos de classpath e compat config. A compressão só entra quando o módulo a declara. Os resultados estão na [auditoria do M05 e do M06](../../../../docs/research/fechamento-dependencias-m05-m06.md#fechamento-de-compilação).

```sh
python3 closure.py fetch aosp-manifest.xml bp
mkdir -p bp/aether_m05_car_sdk && cp car_sdk.bp bp/aether_m05_car_sdk/Android.bp
python3 closure.py closure bp aosp-manifest.xml --have presentes.txt \
    --root PermissionController --root SafetyCenterResources --root ExtServices-tplus --root SdkSandbox \
    --prune packages/modules/Virtualization/microdroid --prune packages/services/Car --json fechamento.json
```

### Ferramentas de host chamadas por caminho

No plano de 9 de dezembro, com os 42 fornecedores sincronizados, a análise do Soong terminou com a mesma poda de Virtualization/microdroid e a seleção não encontrou regras de erro. O `ninja -n` parou em `out/host/linux-x86/bin/manifest-merger`, entrada da mesclagem de manifesto do PermissionController, sem regra e sem arquivo. O Soong r1 chama essa e outras ferramentas por `HostToolPath` e `HostBinToolVariable`, sem dependência de módulo, e a leitura estática não as via. O fechamento estático passou a incluir as ferramentas usadas na compilação Java e de apps. Com elas, 933 módulos alcançaram 150 projetos e somente `prebuilts/manifest-merger` ficou fora da seleção anterior. A lista de sincronização agora tem 43 projetos.

Outros cinco donos de ferramentas de host também faltam no checkout: system/libvintf, external/rust/crates/bindgen-cli, external/doclava, external/fsverity-utils e external/jsilver. Pela leitura do Soong, essas ferramentas servem a VINTF, Rust, documentação e imagens de sistema, e não entram no fechamento dos quatro APKs. Isso é inferência da leitura estática.

O Ninja informa só a primeira entrada ausente. Por isso a seleção também procura, nos insumos de cada APK, caminhos que não são saída de nenhuma regra nem existem no checkout, e lista todos de uma vez antes do plano. O caso sintético de `check_recipe.py` verifica essa recusa com a ferramenta ausente nos quatro pacotes.

### Baselines do API lint do metalava

Com o `manifest-merger` presente, o plano de 9 de dezembro passou e o build executou 6.133 de 6.189 passos. Duas regras pararam: as do metalava para os stubs `system` e `module_lib` de `framework-connectivity-t`. O mesmo comando do metalava gera os stubs e roda o API lint. A regra MissingPermission não encontrou o campo `Manifest.permission.THREAD_NETWORK_PRIVILEGED` exigido por seis métodos de `ThreadNetworkController`. Uma segunda execução com `ninja -k 0` reaproveitou o grafo e não encontrou outra falha. Os passos dependentes desses stubs ficaram fora dessa verificação.

No `frameworks/base` r1, esse campo é declarado com `@FlaggedApi` em `core/api/system-current.txt`. Os jars `public`, `system` e `module-lib` de `prebuilts/sdk/current` no r1 não o contêm. O SHA-256 do jar de sistema conferido é `ec648d55…`, o mesmo registrado no Colab. O SDK 35 publicado só cita a permissão como texto em `@RequiresPermission`. O upstream compila o SDK a partir do fonte, que traz o campo. A divergência vem da escolha do SDK pré-compilado. No Soong r1, só a propriedade `api_lint.enabled` liga o lint. `WITHOUT_CHECK_API` desliga apenas as comparações com a API atual e a lançada. [Manifest r1](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/res/AndroidManifest.xml) · [droidstubs.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/droidstubs.go#1212) · [Baseline module-lib](https://android.googlesource.com/platform/packages/modules/Connectivity/+/refs/tags/android-15.0.0_r1/framework-t/api/module-lib-lint-baseline.txt)

**Extensão restrita do baseline.** Quando o build de um APK falha, [workspace.py](workspace.py) `baseline` lê o log. Ele aceita somente falhas cuja saída inclui `api_lint.timestamp` e cujos erros são MissingPermission. A permissão também precisa ser um campo `@FlaggedApi` de `Manifest.permission` nas APIs do `frameworks/base` do checkout e faltar nos três jars do SDK pré-compilado. As entradas novas vêm do baseline que o próprio metalava gravou no sandbox. Elas precisam corresponder exatamente aos erros do log e são acrescentadas aos bytes do commit do projeto. O registro fica em `m05-state/baselines.tsv` com os SHA-256 de origem e de resultado. A verificação de limpeza do checkout aceita o arquivo modificado somente com esses dois hashes e com o conteúdo upstream como prefixo. Cada candidato exportado registra os baselines estendidos. São no máximo duas extensões por APK. Outra falha, um timeout ou um baseline já estendido interrompem o build.

**Alternativas e revisão.** Voltar ao SDK compilado a partir do fonte traria de volta os stubs de todos os módulos mainline, descritos acima. Uma variável de ambiente não desliga o lint. Alterar o Soong ou o `Android.bp` mudaria o grafo de compilação. No `droidstubs.go`, o baseline entra apenas pelas opções `--baseline:api-lint` e `--update-baseline:api-lint`. A geração dos stubs não usa esse arquivo. Revise esta escolha se um APK admitido referenciar uma permissão flagged como campo, ou se aparecer um erro de lint de outro tipo.

### Bibliotecas do R8 do system server

O build de 10 dez. 2026 executou 10.170 de 10.981 passos e parou no R8 de `service-permission.impl`, o jar de system server de `com.android.permission`. O R8 não encontrou `android.net.ProxyInfo`, referenciado por `DevicePolicyManager.setRecommendedGlobalProxy`, nem `android.nfc.cardemulation.CardEmulation`, referenciado por `WalletRoleBehavior` do role controller. As defaults `framework-system-server-module-optimize-defaults` do r1 declaram `ignore_warnings: false`, então o R8 estrito também é upstream.

Leitura do fonte r1:
- Com o SDK compilado a partir do fonte, `system_server_current` é o módulo `android_system_server_stubs_current` ([sdk.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/sdk.go)). Os stubs não atualizáveis de `module_lib` dentro dele têm `libs: non_updatable_api_deps_on_modules` ([api/Android.bp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/api/Android.bp)), que são `sdk_system_current_android`, `sdk_module-lib_current_framework-tethering` e `sdk_module-lib_current_framework-connectivity-t`.
- O Soong passa ao R8 essas `libs` transitivas como `-libraryjars` ([dex.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/dex.go)). O `sdkDeps` acrescenta ainda `framework`, `ext` e as bibliotecas core platform como dependências `proguard-raise` ([java.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/java.go)).
- Com o SDK pré-compilado, `system_server_current` é só o arquivo `prebuilts/sdk/current/system-server/android.jar`, sem dependências transitivas nem `proguard-raise`.

Medição: o `prebuilts/sdk/current/system/android.jar` r1 (`ec648d55…`) contém as duas classes. O `system-server/android.jar` (`fffd8c16…`) não contém nenhuma.

Nas três raízes, só `service-permission`, `service-adservices` e `service-sdksandbox` rodam o R8 estrito com `system_server_current`. Todos usam o arquivo de regras `packages/modules/common/proguard/system-server.pro`. [workspace.py](workspace.py) `r8` faz o seguinte:
- confere o SHA-256 r1 desse arquivo e do `Android.bp` que o liga às defaults;
- confere a lista `non_updatable_api_deps_on_modules`;
- acrescenta aos bytes do commit uma linha `-libraryjars` para cada um dos três jars, com caminho relativo ao arquivo de regras, como o R8 resolve;
- registra os SHA-256 de origem, de resultado e dos jars em `m05-state/r8_library.tsv`.

O `ignore_warnings: false` não muda, e nenhuma regra `-dontwarn` é acrescentada. A verificação de limpeza do checkout aceita o arquivo só com o conteúdo registrado. Cada exportação registra `r8_library`. Como nenhum `Android.bp` muda, o Soong não refaz a análise, e o Ninja só repete o R8 desses módulos.

[r8_library_probe.sh](r8_library_probe.sh) reproduz o caso com o `r8.jar` r1 (R8 8.6.2-dev, `4a84f757…`), a mesma versão do log do Colab. Uma classe que referencia `CardEmulation` passa pelo R8 com o `system-server/android.jar` como biblioteca e as regras incluídas a partir da raiz. Com as regras r1, o R8 falha pela classe ausente. Com as regras do `workspace.py` (`4833f55b…`), passa.

**Diferença que permanece.** O R8 upstream também recebe o jar de implementação `framework`, `ext` e as bibliotecas core platform, que só existem com o SDK compilado a partir do fonte. Com só as APIs, o R8 pode remover um método que sobrescreve um método oculto do framework. A verificação pendente compara o `unused.txt` de cada um dos três módulos com os métodos do `framework.jar` Google da imagem de referência.

**Resultado da verificação (10 dez. 2026).** [r8_unused.py](../audit/r8_unused.py) leu os `unused.txt` do build `e810c1b3` e a dex das três javalibs exportadas. Para cada método de instância removido de uma classe mantida, ele procurou na hierarquia da classe um método não privado com o mesmo nome e os mesmos parâmetros. A hierarquia atravessa a dex do programa e os jars Google `framework*.jar`, `ext.jar` e as bibliotecas core platform. O método é marcado quando a hierarquia vista pelo nosso R8, montada a partir dos quatro jars de API, não tem esse método.
- Contagens:
  - `service-permission`: 1.530 métodos removidos, 2 marcados.
  - `service-adservices`: 88 removidos, nenhum marcado.
  - `service-sdksandbox`: 2.112 removidos, 26 marcados.
- Todos os 28 são `getTransactionName(int)` e `getMaxTransactionId()` de `Stub` AIDL, que sobrescrevem os métodos `@hide` de `android.os.Binder`. São 1 classe em permission e 13 em sdksandbox.
- No controle, os jars Google entram também como biblioteca do R8 e nenhum método é marcado.
- Nenhum supertipo ficou sem resolver. As 78 classes ausentes da dex não estão no mapeamento do R8, o que mostra que foram removidas inteiras.
- As javalibs Google 352090000 mantêm os dois métodos em 8 dessas 14 classes: `IAndroidFuture$Stub` e 7 de sdksandbox. Nas outras 6, não há os dois métodos.

No `Binder.java` r1 (`d08bae53…`), os dois métodos têm corpo padrão `null` e `0`. Eles só são chamados por `getTransactionTraceName` e por `execTransactInternal`, e o nome do trace só é montado com `Trace.isTagEnabled(TRACE_TAG_AIDL)`. A varredura das instruções Dalvik de todos os jars de `system/framework` e das javalibs APEX da imagem encontrou chamadas só nesses dois métodos de `Binder`. O JNI r1 de `Binder` e `Trace` não os consulta. Pela leitura do fonte, a remoção só muda o nome das fatias AIDL do servidor nesses `Stub` com o tag AIDL ativo, de `::<método>::server` para `::#<código>::server`. O despacho por `onTransact` não muda. Mesmo assim, os bytes de `service-permission.jar` e `service-sdksandbox.jar` diferem dos que o R8 upstream produziria. A equivalência do payload desses dois APEX depende da decisão abaixo.

Pelo Soong r1 (`java.go` `sdkDeps`, `dex.go`), o R8 upstream recebe como `-libraryjars` os `RepackagedHeaderJars` de `config.FrameworkLibraries` (`ext` e `framework`) e das bibliotecas core platform. Com `useFiles`, não recebe nenhum deles. Esta é a condição de revisão prevista acima. O mantenedor aprovou reproduzir o contexto completo de bibliotecas do r1.

**Contexto de bibliotecas do r1.** Para `sdk_version: system_server_current` com o SDK compilado a partir do fonte (`toModule` em `sdk.go`), o R8 r1 recebe:
- como `proguard-raise`, os header jars de `legacy.core.platform.api.stubs` e `core-lambda-stubs` (`LegacyCorePlatformBootclasspathLibraries`) e de `ext` e `framework` (`FrameworkLibraries`, `config.go`);
- como `bootclasspath`, `android_system_server_stubs_current` e `core-lambda-stubs`;
- as `libs` do módulo e as `libs` transitivas.

No r1, `framework` é um `java_library` com `static_libs` `framework-minus-apex`, `framework-non-updatable-unbundled-impl-libs`, `app-compat-annotations` e `framework-updatable-stubs-module_libs_api`. O último é criado pelo `combined_apis` de `frameworks/base/api` (`api.go`) com os `.stubs.module_lib` de cada módulo do `bootclasspath`, exceto os três core e `framework-virtualization`/`framework-location`. Assim, o header jar de `framework` contém também a API module-lib de 26 módulos mainline. O [closure.py](closure.py) agora cria esses módulos do `combined_apis` e resolve `X.stubs*` de um `java_sdk_library` pelo metalava. Ele não segue mais a implementação. Sobre os 355 projetos do checkout atual, o fechamento estático dos quatro header jars tem 750 módulos em 143 projetos. Os 26 `.stubs.module_lib` resolvem para fontes presentes no checkout. O único projeto ausente é `packages/modules/CrashRecovery`, alcançado só pelo ramo `soong_config` `release_crashrecovery_module`.

[r8_libraries.py](r8_libraries.py) mede no Colab sem compilar e sem alterar `out/`:
- `snapshot` guarda o comando, `proguard_configuration`, `proguard_dictionary`, `proguard_usage.zip` e o jar dex de cada R8 usado pelos APEX, para a comparação depois;
- `measure` audita o fechamento Ninja dos header jars como o das raízes APEX, com regras de erro, entradas sem regra e validações;
- `measure` também faz o dry run e conta os passos, os comandos do metalava e os projetos.

O fechamento estático indica que esse build gera, pelo metalava, os stubs module-lib dos 26 módulos mainline a partir do fonte. A medição no grafo Ninja decide se isso é o que o mantenedor pediu para interromper.

**Medição no Colab (10 dez. 2026).** No `out/` do build concluído, os quatro header jars já estavam compilados e atualizados. O dry run respondeu `ninja: no work to do`, com 0 passos e 0 metalava. O fechamento não tem regras de erro nem entradas sem regra. Os 10 mil passos anteriores já produziram os `.stubs.module_lib`, e nenhuma compilação de módulos mainline falta.

`rerun` executou o R8 r1 fora de `out/` duas vezes:
- **Controle:** o comando sem mudança. Reproduziu o build byte a byte em dex, `unused.txt` e mapping nos três módulos.
- **Contexto r1:** a ordem de `dex.go`, com as regras r1. O `android_system_server_stubs_current` compilado a partir do fonte não está no `out/`, e o bootclasspath usou o `system-server/android.jar` pré-compilado (registrado).

[r8_compare.py](../audit/r8_compare.py) comparou classes, membros, referências, código normalizado por método, `unused.txt` e mapping:
- `service-adservices` saiu idêntico.
- Em `service-permission` e `service-sdksandbox`, nenhuma classe ou campo mudou. Há só duas diferenças:
  1. `getTransactionName`, `getMaxTransactionId` e o estático `getDefaultTransactionName` ficam em `IAndroidFuture$Stub` e em 7 `Stub` de sdksandbox, num total de 24 métodos. São as mesmas 8 classes em que as javalibs Google os mantêm.
  2. 10 chamadas `invoke-interface List/Set.equals` em 3 métodos passam a `invoke-virtual Object.equals`: 6 em `SafetyCenterConfigReader$Broadcast.equals`, 2 em `SafetyCenterIssueDeduplicator$DeduplicationInfo.equals` e 2 em `SdkSandboxStorageManager$SubDirectories.isValid`. As javalibs Google têm a mesma forma. É o rebinding do R8 com a biblioteca core platform primeiro. Um registro anterior contou 9; a contagem por `dexdump` das duas variantes corrige para 10.

[r8_library_order_probe.sh](r8_library_order_probe.sh) mostra, com o `r8.jar` r1, que o R8 usa a primeira definição de uma classe de biblioteca duplicada. O `-libraryjars` do arquivo de regras vem depois da linha de comando. Por isso, acrescentar os header jars ao `system-server.pro` não reproduz o contexto r1. No Soong r1, a ordem do `dex.go` com `proguard-raise` só existe com `useModule`, e `AlwaysUsePrebuiltSdks` é global.

**Decisão.** O mantenedor aprovou manter o produto compilado e aceitar a divergência, condicionada aos contratos funcionais e de segurança. Não haverá nova compilação no Colab por causa dela. O [ADR 026](../../../../docs/decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server) registra causa, escopo, evidências e condições de revisão. A [prova diferencial](../../../differential/README.md#variantes-r8-do-system-server) executa as duas variantes dos módulos.

**Alternativas.** Voltar ao SDK compilado a partir do fonte reproduz exatamente o upstream, mas traz de volta os stubs de todos os módulos mainline e o panic do Virtualization. Colocar os jars em `libs` dos três `Android.bp` mudaria também o classpath do javac e refaria a análise do Soong. `-dontwarn` ou `ignore_warnings: true` relaxariam a verificação e não foram considerados. Revise esta escolha se o `unused.txt` de algum dos três módulos tiver um método que sobrescreve um método oculto do framework.

### Retomada no Colab

Abra o [notebook](m05_packages.ipynb) e use **Executar tudo**. No modo `backup`, ele reutiliza o runtime existente ou recupera a cópia integral de 301 projetos com o script salvo no Drive, que confere as 40 partes antes de extrair. O checkout salvo da receita contém o patch local do seletor e bytecode do Python. A célula de carregamento descarta somente esses arquivos, recusa qualquer outra alteração e fixa a revisão. Em seguida, `sync` acrescenta os fornecedores, `plan` executa as rodadas de análise e a verificação do fechamento, e `build` compila e exporta os candidatos. As etapas gravam seus logs em `MyDrive/Aether/m05-r1/<etapa>-<data>.log`. O modo `checkpoint` parte dos 235 projetos da APEX 0004 e sincroniza 58 projetos.

No runtime de 9 de dezembro, o script de recuperação saiu com o status 2. A célula não capturava a saída. O status 2 é o do `tar` com o diagnóstico `Directory renamed before its status could be extracted`, conhecido desde a AET-024, e encerrou o script antes das verificações finais. Essa leitura da causa é uma inferência. A célula passou a exibir a saída e a gravá-la em `/content/aether-m05-recover.log`. Ela só segue para a reconciliação quando há esse diagnóstico, o status 2 e os três diretórios. A célula de reconciliação repete as verificações finais do script, e um workspace só é reutilizado com o marcador da verificação.

## Receita APEX em lotes

Depois da [auditoria do M05 e do M06](../../../../docs/research/fechamento-dependencias-m05-m06.md#receita-consolidada-do-colab), a receita passou a compilar as três raízes APEX do produto r1 em vez de quatro APKs isolados:
- `com.android.permission`, com PermissionController e SafetyCenterResources;
- `com.android.extservices`, a variante com ExtServices-sminus que o `base_system.mk` r1 instala;
- `com.android.adservices`, com AdServicesApk e SdkSandbox.

O `com.android.extservices_tplus` e o ExtServices-tplus já exportado ficam fora do perfil definitivo. A exportação antiga continua inspecionável por `EXPERIMENTAL`, em [inputs.py](inputs.py).

**Lote 0.** `sync` acrescenta de antemão os sete projetos que só extservices e adservices alcançam. A lista de fornecedores passa a 50.

O plano de 9 dez. 2026 parou em `com.android.extservices`. O NOTICE do APEX lê a metadata de licença do `libandroid` de plataforma, que chega pelo stub NDK que `libextservices_jni` liga. Nesse checkout, o `libandroid` era uma regra de erro por falta de `libharfbuzz_ng`, `libminikin` e `libfmq`. Permission e adservices passaram. `sync` agora acrescenta também os 30 fornecedores do fechamento de `libandroid`, e a lista vai a 80.

O plano seguinte passou pelo `libandroid` e parou em `inputconstants-rust`. O backend Rust do AIDL r1 acrescenta `libstatic_assertions` e `libasync_trait` a todo crate gerado, e o fechamento estático não modelava isso. Os dois crates entraram, e a lista vai a 82. Nada foi podado, e a verificação do NOTICE continua ativa. A cadeia e a lista estão na [auditoria](../../../../docs/research/fechamento-dependencias-m05-m06.md#fechamento-de-compilação). `plan` seleciona em [inputs.py](inputs.py) o `.apex` assinado de cada raiz e o APK sem assinatura de cada membro no caminho desse `.apex`. O fechamento de cada um segue as entradas e as validações que o Ninja anexa ao APEX, como `apex_sepolicy_tests` e a validação do linkerconfig. A seleção recusa regras de erro e entradas sem regra e lista todas as raízes bloqueadas de uma vez. `edges.tsv` tem uma linha por raiz e por membro: lote, nome e saída.

**Lotes 1 a 3.** `build` compila o `.apex` de uma raiz por vez. Depois exporta cada membro com `export.py save` e a raiz com `export.py save-apex`. A exportação da raiz contém:
- o APEX assinado com as chaves de teste públicas do r1, como referência estrutural;
- a árvore `image.apex` compactada com os modos, recusando links simbólicos e entradas especiais;
- `file_contexts`, `canned_fs_config`, `apex_manifest.pb`, `NOTICE.html.gz` e o rsp `copy_commands`;
- o SHA-256 de `apexer`, `avbtool`, das ferramentas ext4 e SELinux e das ferramentas do contêiner.

O lote termina com `m05-state/lot-<apex>.done`, que registra o manifesto e as arestas do lote. Numa nova execução, lotes com o mesmo marcador são pulados.

**Lote 4.** `export.py index` relê do Drive todas as exportações do manifesto, confere os hashes e exige exatamente os lotes selecionados. O resultado é gravado em `index.json`.

**Reuso.** Os intermediários do `out` da cópia de retomada são reaproveitados pelo Ninja quando o grafo não muda. Um APK reaproveitado só conta como compatível se tiver os mesmos bytes já revisados em [roles.py](../roles.py). A comparação é feita no Mac.

**Teste.** `check_recipe.py` usa o Ninja r1 original sobre um grafo sintético. Ele cobre a seleção das três raízes e dos cinco membros, a recusa por regra de erro, por ferramenta ausente num membro e por ferramenta ausente só na validação do APEX, e a recusa de raiz duplicada. Cobre também a exportação do APEX, a recusa sem a proveniência das ferramentas ou com link simbólico na árvore, o reuso de uma exportação idêntica, o índice e a adulteração. [Registros](../../../../tasks/evidencias/030-binder-system-server.tsv)

A compilação remota desta receita ainda não foi executada.
