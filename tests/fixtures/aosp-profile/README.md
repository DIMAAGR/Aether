# Perfil experimental AOSP do M05

A receita compila os recursos e o manifesto do pacote `android` e os recursos, manifesto e DEX de `android.ext.shared` a partir da tag `android-15.0.0_r1`. O produto parcial existe em `target/m05-aosp-profile/<sha256>/`. Ele não é uma imagem inicializável.

Na raiz do checkout, inicialize a autoridade uma vez e compile o perfil. A receita usa Python com o filtro de extração de arquivos do módulo tarfile, JDK com keytool, SDK Android 35 e Build Tools 35.0.0 e 36.1.0 para macOS. O D8 da versão 36.1.0 suporta o nível 35.

```sh
python3 tests/fixtures/aosp-profile/build.py init-authority
python3 tests/fixtures/aosp-profile/build.py build
```

A autoridade reside no diretório administrativo Git do checkout, em `aether-m05-fixture-authority-v1`. O diretório privado tem modo 0700 e os arquivos têm modo 0600. A perda dessa identidade exige uma nova composição e invalida a continuidade das assinaturas locais. O build exige inicialização explícita e nunca gera chaves ao reabrir. O proprietário do checkout pertence à fronteira de confiança. Só os artefatos públicos da composição vão para o diretório de produto.

O primeiro build baixa fontes fixadas do Gitiles. O cache é reutilizável. A verificação cobre caminhos, tipos, modos e SHA-256 dos conteúdos das árvores, inclusive NOTICE. O Gitiles pode regenerar os metadados de transporte do tar. Para arquivos avulsos a verificação cobre os bytes originais. Os sete flags do manifesto derivam da configuração root/AP3A sob o padrão desabilitado do aconfig. O AAPT2 compila a tabela de cores remotas separadamente e incorpora os assets do módulo. A receita de ExtShared inclui a biblioteca declarada no manifesto e a classe Version original. Os avisos upstream acompanham cada pacote.

Para confrontar o resultado com o Android autorizado, substitua os dois argumentos pelos caminhos da saída e da cópia fixada de `/system/framework/framework-res.apk`. A prova necessita do AVD inicializado.

```sh
tests/differential/reference.sh start
python3 tests/differential/aosp-profile.py "$produto" "$framework_google" --android
```

A sonda executa o verificador de assinatura completa e SigningDetails da referência em arquivos temporários de shell. A imagem e os pacotes instalados do oráculo ficam preservados. A opção sem `--android` executa a parte local da prova. A decisão de autoridade e os requisitos de admissão no bootstrap constam na [ADR 025](../../../docs/decisions/decisoes.md#adr-025--autoridade-experimental-das-fixtures-aosp).

## Instalador privilegiado do perfil

A receita seletiva usa Gradle 8.14.1, o JDK 21 do Android Studio, o system SDK da revisão r1 e o aconfig de produção da mesma revisão. O catálogo Gradle contém os SHA-256 do grafo observado para AGP, Kotlin, AndroidX, XZ e dependências transitivas. O SDK público instalado fica intacto. Os repositórios Maven e Gitiles são necessários no primeiro build. Os builds seguintes podem reutilizar os dois caches locais.

```sh
python3 tests/fixtures/aosp-profile/installer.py --gradle "$gradle_8_14_1" --jdk "$jdk_21"
python3 tests/fixtures/aosp-profile/build.py build --installer \
  target/m05-aosp-profile/03fb196ace726a5f6e3ef18bf84157a6ec3a395d64fbc0578f999602f4f35702.apk
```

A aplicação inclui o fonte Java/Kotlin de PackageInstaller, flags de produção, recursos do produto default e filtros originais de Activity. A etapa `packageRelease` gera um APK sem assinatura. O compositor aceita somente o SHA-256 desse build, copia a allowlist original para a partição system e assina a cópia na posição priv-app. A prova do AVD analisa o arquivo como arquivo temporário e testa os dois intents com os filtros do próprio parser Android.

A mesclagem AndroidX acrescenta um provedor privado de inicialização e a permissão de assinatura do receptor dinâmico do próprio pacote. O provedor tem `exported=false`. A auditoria lint de distribuição do frontend Gradle reportou recursos de televisão sem valor default e traduções extras. O build da fixture reproduz os bytes de empacotamento. A validação da interface do instalador e a distribuição do aplicativo continuam fora da capacidade demonstrada.

## Pacotes de papel do r1

O PackageManager r1 também exige o controlador de permissões, a extensão de serviços e o serviço do SDK sandbox. A receita do Colab compila PermissionController, SafetyCenterResources, ExtServices-tplus e SdkSandbox e exporta cada APK sem assinatura com o manifesto do fonte e a proveniência do produto ([receita](colab/README.md)). O compositor recebe os quatro diretórios exportados juntos:

```sh
python3 tests/fixtures/aosp-profile/build.py init-authority --apps
python3 tests/fixtures/aosp-profile/build.py build --installer "$instalador" \
  --candidate "$permission_controller" --candidate "$safety_center" \
  --candidate "$ext_services" --candidate "$sdk_sandbox"
```

O contrato fica em [roles.py](roles.py) e vem dos `Android.bp` e do empacotamento do Soong no r1.

| Pacote | APEX | Posição | Certificado no r1 |
| --- | --- | --- | --- |
| com.android.permissioncontroller | com.android.permission | priv-app, com allowlist | `platform` |
| com.android.safetycenter.resources | com.android.permission | priv-app | `com.android.safetycenter.resources` |
| android.ext.services | com.android.extservices | priv-app, com allowlist e JNI | padrão do produto, `testkey` |
| com.android.sdksandbox | com.android.adservices | app | `sdk_sandbox` |

O Soong instala um app de APEX em `app/` ou `priv-app/<nome>@<BUILD_ID>/` e a allowlist em `etc/permissions`. Para o r1, o BUILD_ID é `AP3A.240905.015.A2`. Dentro de um APEX, o JNI fica embutido e sem compressão. Um app sem `certificate` recebe o certificado padrão do produto. [apex.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/apex/apex.go) · [app.go](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/java/app.go)

Os dois certificados ausentes de `mac_permissions.xml` ficam numa autoridade separada, `aether-m05-fixture-app-authority-v1`, com os mesmos modos da primeira. Criá-la não altera as chaves já usadas pela política MAC.

A admissão confere cada exportação com `export.py inspect` sobre a cópia que será assinada. Ela exige os quatro papéis com o mesmo manifesto resolvido e o produto com SDK pré-compilado, e só aceita bytes sem assinatura listados em `APPROVED`. A lista contém as quatro exportações revisadas do build de 9 de dezembro: receita `17895140`, manifesto resolvido `55a20f3d…` e os dois baselines de lint do Connectivity estendidos. A revisão usou `export.py inspect` e o AAPT2 para conferir pacote e componentes. Conferiu também as permissões privilegiadas contra as allowlists r1, com os níveis de proteção do framework-res da sessão, e os ELF do JNI. Depois da assinatura, o JNI precisa estar em `lib/arm64-v8a`, sem compressão, com o conteúdo alinhado a 16 KiB e segmentos PT_LOAD AArch64 alinhados a 16 KiB. A saída é a árvore de conteúdo de cada APEX em `apex/<nome>/`, com a allowlist e a licença upstream. Ela ainda não é um arquivo APEX montável. Projetar os três APEX na sessão é um contrato separado do hospedeiro.

A composição com o instalador e os quatro pacotes publicou `target/m05-aosp-profile/16d41c0c…`. O `apksigner` do SDK confirmou cada signatário: `platform` para PermissionController e PackageInstaller, `testkey` para ExtServices-tplus, `sdk_sandbox` para SdkSandbox e o certificado próprio de SafetyCenterResources. O `zipalign -c -P 16` aceitou os cinco APKs. O valor `unsigned` impresso para um pacote de papel é o SHA-256 depois do `zipalign`, antes da assinatura.

```sh
python3 -I tests/fixtures/aosp-profile/check_roles.py
```

Sem o toolchain Android, essa verificação cobre:
- as recusas de papel ausente, duplicado, desconhecido, não aprovado, de outro manifesto, de outro APEX e de produto antigo;
- os caminhos de instalação e a separação entre as duas autoridades;
- as recusas de JNI fora de arm64-v8a, comprimido, desalinhado, com PT_LOAD de 4 KiB ou de outra arquitetura.

### Perfil definitivo com ExtServices-sminus

Em 9 de dezembro de 2026, o mantenedor aprovou a composição do produto r1: `base_system.mk` instala `com.android.extservices`, com ExtServices-sminus, `android.ext.adservices` e TFLite, e a referência Google tem a mesma composição. O perfil definitivo passou a ter cinco papéis:
- PermissionController e SafetyCenterResources em `com.android.permission`;
- ExtServices-sminus em `com.android.extservices`, com a allowlist `android.ext_sminus.services.xml`;
- AdServicesApk e SdkSandbox em `com.android.adservices`. AdServicesApk é privilegiado, usa a allowlist `com.android.adservices.api.xml` e o certificado próprio `com.android.adservices.api`, que fica na autoridade de apps.

O ExtServices-tplus revisado (`74231c99…`) e o perfil `16d41c0c…` ficam como artefatos experimentais, fora do perfil definitivo (`EXPERIMENTAL` em [roles.py](roles.py)). Os bytes de ExtServices-sminus (`fb374320…`) e AdServicesApk (`db59af9b…`) vêm da exportação `9652a8ef…` da [receita APEX](colab/README.md#receita-apex-em-lotes) e foram revisados em 10 dez. 2026 com [review_roles.py](review_roles.py):

```sh
python3 tests/fixtures/aosp-profile/review_roles.py "$exportacao" "$framework_res" "$relatorio"
```

O script confere, para os cinco papéis:
- pacote, `sharedUserId` e ausência de `debuggable` e `testOnly`;
- componentes exportados;
- permissões privilegiadas, pelo nível de proteção do framework-res da sessão, contra a allowlist r1 do papel. Em app não privilegiado, as permissões privilegiadas ficam registradas como não concedíveis;
- o JNI, com `check_native`, na cópia `zipalign -P 16 4` que o assinador produz.

Os cinco passaram sem violação. Os três papéis já aprovados serviram de controle.
- **ExtServices-sminus.** 17 permissões pedidas, 4 privilegiadas, todas na allowlist `android.ext_sminus.services.xml`, e nenhum componente exportado. Os quatro ELF do JNI estão em `arm64-v8a`, com PT_LOAD de 16 KiB.
- **AdServicesApk.** 13 permissões pedidas e 1 privilegiada, na allowlist `com.android.adservices.api.xml`. Nenhum componente exportado e nenhum JNI.
- **Permissão de ODP.** Os dois pedem `android.permission.ondevicepersonalization.NOTIFY_MEASUREMENT_EVENT`, que o framework-res não declara. Ela vem do módulo OnDevicePersonalization, fora do perfil, e fica sem concessão.

O comando `build.py add-app-roles` acrescentou o alias `com.android.adservices.api` à autoridade de apps. Ele gera só os aliases ausentes numa cópia, confere que os certificados existentes não mudaram e substitui o keystore atomicamente. As impressões SHA-256 de `testkey` e `com.android.safetycenter.resources` continuaram as mesmas.

A composição com o instalador e os cinco papéis publicou `target/m05-aosp-profile/1326e6aa…`. Os digests antes da assinatura coincidem com as cópias `zipalign` da revisão.

## Ferramentas do payload APEX no Mac

[apex-tools/run.sh](apex-tools/run.sh) compila no Mac o `mke2fs`, o `e2fsdroid`, o `resize2fs` e o `sefcontext_compile` das fontes r1, nas revisões de um `resolved.xml`. Depois refaz o sistema de arquivos do payload de um APEX montado em Linux pelo `apexer` r1 e compara os dois:

```sh
tests/fixtures/aosp-profile/apex-tools/run.sh RESOLVED_XML APEX NOME_DO_FILE_CONTEXTS WORK
```

Com o APEX ART `d07ebc31…`, a imagem saiu idêntica byte a byte. O resultado está na [auditoria](../../../docs/research/fechamento-dependencias-m05-m06.md#ferramentas-do-payload-compiladas-no-mac).
