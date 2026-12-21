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

## Montagem local dos APEX

[apex-tools/apex.py](apex-tools/apex.py) roda no Mac o `apexer.py` r1 sem modificações. Ele usa as ferramentas compiladas por `run.sh`, o `avbtool.py` r1 e o `aapt2` 35. As fontes vêm do Gitiles nas revisões do `resolved.xml` da exportação e são conferidas por SHA-256. Os protos são compilados por `grpcio-tools`, instalado com hashes fixados de [requirements.txt](apex-tools/requirements.txt). Fontes e ferramentas chegam ao diretório de trabalho como clones do [repositório de artefatos](../../support/artifacts.py).

```sh
# payload sem assinatura contra o APEX de referência da exportação
python3 -I tests/fixtures/aosp-profile/apex-tools/apex.py equivalence WORK EXPORT_DA_RAIZ
# identidades locais dos três módulos, uma única vez
python3 -I tests/fixtures/aosp-profile/apex-tools/apex.py init-authority
# APEX assinado com os papéis do perfil publicado
python3 -I tests/fixtures/aosp-profile/apex-tools/apex.py assemble WORK EXPORT_DA_RAIZ PERFIL
```

**Equivalência.** `equivalence` roda o `apexer --unsigned_payload_only` com a árvore, o `file_contexts`, o `canned_fs_config` e o `apex_manifest.pb` que o Soong passou ao `apexer` no Linux. O sistema de arquivos deve ser igual, byte a byte, ao payload de referência antes do footer AVB. O hashtree é recalculado sem assinatura com o salt que o `apexer` deriva do manifesto e deve ter os mesmos bytes e a mesma raiz. A assinatura da referência usa a chave de teste pública do r1 e fica fora da comparação.

**Autoridade.** `init-authority` cria `.git/aether-m05-fixture-apex-authority-v1`, fora da árvore versionada, com diretório 0700 e arquivos 0600. Cada módulo tem uma chave RSA 4096 de payload AVB e um alias RSA 4096 próprio no keystore de contêiner. As duas chaves de um módulo são distintas.

**Montagem.** `assemble` exige que os APKs da árvore exportada sejam exatamente os APKs de `apex/<módulo>` do perfil, já revisados e assinados pelo `build.py`, e os substitui. As allowlists do perfil devem ter os mesmos bytes das exportadas. O `apexer` monta o payload e o contêiner com o `apex_build_info.pb` da referência, a chave de payload do módulo e `--do_not_check_keyname`, que mantém a propriedade AVB `apex.key` igual ao nome do módulo, como na referência. O `zipalign` alinha a 4096 toda entrada sem compressão, como o `signapk -a 4096` do Soong, e o `apksigner` 35 assina o contêiner com v1 (`CERT`) e v3. Antes de gravar `assembly.json`, a verificação confere:
- o certificado do contêiner com o do módulo, e o esquema v3;
- as entradas do ZIP iguais às da referência, com `AndroidManifest.xml`, `resources.arsc`, `apex_manifest.pb`, `apex_build_info.pb` e `assets/NOTICE.html.gz` com os mesmos bytes;
- `apex_payload.img` e `resources.arsc` sem compressão e toda entrada assim armazenada alinhada a 4096;
- `apex_pubkey` igual à chave pública do payload do módulo;
- `avbtool verify_image` com a chave do módulo, SHA256_RSA4096, hashtree sha256 e `apex.key` igual ao módulo;
- módulos diferentes nas chaves de payload e de contêiner;
- pacote e versão `352090000` pelo `aapt2`;
- o conteúdo do payload, extraído pelo `debugfs`, igual à árvore montada.

Três adulterações precisam ser recusadas: um byte invertido no payload, a chave de payload de outro módulo e o certificado de contêiner de outro módulo.

Resultado de 10 dez. 2026, com a exportação `9652a8ef…` e o perfil `1326e6aa…`:

| APEX | Payload refeito | APEX assinado | Contêiner | Chave do payload |
| --- | --- | --- | --- | --- |
| `com.android.permission` | 23.519.232 bytes idênticos, hashtree e raiz iguais | `9c42fc3c…` | `13b55f01…` | `1b38a04f…` |
| `com.android.extservices` | 24.244.224 bytes idênticos, hashtree e raiz iguais | `8a67f646…` | `b860dec7…` | `17d1da7a…` |
| `com.android.adservices` | 22.257.664 bytes idênticos, hashtree e raiz iguais | `daaae2cc…` | `d0649eea…` | `d8a2513c…` |

As três montagens passaram em todas as verificações e recusaram as três adulterações. Uma segunda montagem das três, em outro diretório de trabalho, reproduziu os mesmos bytes. A primeira versão, com os contêineres `65d530a5…`, `5d5e9532…` e `3c7ce36b…`, alinhava só o payload. O PackageManager original recusou o de adservices, porque o `resources.arsc` não ficou alinhado. Os três APEX estão no repositório de artefatos por SHA-256. [Evidências](../../../tasks/evidencias/030-binder-system-server.tsv)

## Projeção verificada dos APEX

[apex-tools/projection.py](apex-tools/projection.py) verifica cada APEX assinado e publica o payload como árvore somente leitura em `target/store/apex/<raiz do hashtree>`. Ele ocupa o lugar do apexd, do dispositivo de loop e do dm-verity. As identidades aceitas estão em [identities.tsv](apex-tools/identities.tsv) e nas chaves públicas de [identities](apex-tools/identities). O material privado continua na autoridade local.

```sh
python3 -I tests/fixtures/aosp-profile/apex-tools/projection.py project WORK RESOLVED_XML target/store/apex \
  com.android.permission=APEX com.android.extservices=APEX com.android.adservices=APEX
python3 -I tests/fixtures/aosp-profile/apex-tools/projection.py classpaths CLASSPATHS_TXT PROJECAO...
python3 -I tests/fixtures/aosp-profile/apex-tools/projection.py check WORK RESOLVED_XML MODULO=APEX...
```

O contêiner é clonado para um diretório privado e lido uma vez. As verificações e a extração usam essa cópia. Em ordem: entradas do ZIP, nome e versão, alinhamento, certificado v3, chave do payload, assinatura AVB e hashtree completo pelo `avbtool` r1, metadados AVB e inodes do payload. O payload só pode ter diretórios e arquivos regulares com um link, nomes normalizados, sem setuid ou setgid e com rótulo SELinux. Links simbólicos são recusados. `entries.tsv` registra modo, dono, rótulo e SHA-256 de cada caminho. O `statfs` da montagem é calculado do superbloco, pela fórmula do ext4, e coincide com a captura da referência nos APEX `i18n`, `runtime` e `statsd`. Reutilizar uma projeção confere de novo as identidades e todos os bytes.

`check` exige o SDK, a autoridade local e o e2fsprogs do Homebrew, e por isso fica fora da baseline do M00. Os 34 casos de 10 dez. 2026 passaram: três aceitações, 18 recusas de contêiner, identidade e projeção, dez casos de inodes em imagens ext4 próprias, um deles aceito, e três controles de `statfs`. Toda recusa deixou o repositório de projeções inalterado e o diretório de preparo vazio.

| APEX | Raiz do hashtree |
| --- | --- |
| `com.android.permission` | `c3c3e20b…` |
| `com.android.extservices` | `19f6b5f6…` |
| `com.android.adservices` | `1906bef1…` |

O uso na sessão está na [suíte diferencial](../../differential/README.md#descoberta-do-serviço-apex).

### SettingsProvider e Shell

Os dois APKs são compilados localmente a partir de `android-15.0.0_r1`. Use o JDK 21 do Android Studio. `REFERENCE` contém os JARs da captura de assets e os JARs base do ART de referência. Repita `--reference` se os JARs estiverem em diretórios distintos. O script confere cada hash antes de gerar as classes de ligação e não inclui essas classes nos APKs.

```sh
python3 tests/fixtures/aosp-profile/settings.py --jdk "$JDK21" --gradle "$GRADLE_8_14_1" --reference "$REFERENCE"
python3 tests/fixtures/aosp-profile/shell.py --jdk "$JDK21" --reference "$REFERENCE"
```

O Gradle 8.14.1 fornece a biblioteca e o compilador Kotlin usados no build do SettingsProvider. A ferramenta gera os bindings das flags e do protobuf a partir dos insumos fixados. Shell usa classes de `androidx.core` e as regras de retenção geradas pelo aapt2. As receitas verificam o SHA-256 dos APKs sem assinatura em `target/m05-aosp-profile`.

Na composição já usada para o instalador e os pacotes de papel, acrescente `--settings` e `--shell` com os APKs gerados. `build.py` assina os dois com a identidade de plataforma já existente e instala suas cópias da fixture em `/system/priv-app`. O teste de boot verifica os hashes assinados e o conjunto completo de pacotes. [Controle e prova do boot](../../differential/README.md#settingsprovider-e-deviceconfig)

### ServiceConnectivityResources do Android 15 r1

`python3 -I tests/fixtures/aosp-profile/connectivity.py` produz o APK **sem assinatura** no CAS e imprime o caminho. Na ausência do objeto, usa o cache local de fontes ou obtém somente o [manifesto e os recursos r1](https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/service/ServiceConnectivityResources/). O digest da árvore inclui modos, nomes, conteúdo e os destinos dos cinco links de operadora para values-mcc310-mnc004. A extração continua recusando links por padrão. O APK usa aapt2 35.0.0, android.jar 35, mínimo 30 e alvo 35. A receita verifica a saída completa antes de reutilizá-la.

A versão do Soong declara module_current e exporta os recursos para o JAR. O teste local usa o SDK público para esta tabela sem código. A [prova diferencial](../../differential/README.md#recursos-de-conectividade) verifica a correspondência dos IDs. A assinatura separada do app, a chave AVB do payload e o certificado do contêiner pertencem à admissão do APEX conforme o ADR 025. Não há instalação do APK sem assinatura.

### APEX seletivo com.android.tethering do M05

A composição local do [ADR 025](../../../docs/decisions/decisoes.md#adr-025--autoridade-experimental-das-fixtures-aosp) usa apexer r1 e ext4. O arquivo `resolved.xml` original está em `m05-state/resolved.xml` no tar 9652a8ef. `ASSETS` aponta para os arquivos de activity-runtime-assets.sh. `CLASS_PATHS` é o diretório com bootclasspath.pb e systemserverclasspath.pb de /apex/com.android.tethering/etc/classpaths do AVD fixado. Uma vez admitidos no CAS, os arquivos são reutilizados pelos digests. A biblioteca JNI seletiva de NetworkStats sai da receita já existente. As quatro ferramentas de host são recuperadas do CAS pelos hashes da prova de equivalência.

A ampliação da autoridade foi feita uma vez neste checkout. `build.py add-app-roles` acrescenta com.android.connectivity.resources à autoridade de aplicativos. `apex-tools/apex.py add-tethering` acrescenta o alias de contêiner na cópia do PKCS12 e um par de payload separado, conferindo os certificados e as chaves públicas anteriores. `projection.py pin` conserva os registros anteriores. Não reinicialize as autoridades para projetar ou verificar artefatos já publicados.

Para montar quando a projeção estiver ausente ou verificar uma projeção existente, use os scripts a partir da raiz do projeto. A montagem não precisa do Colab.

```sh
tools=tests/fixtures/aosp-profile/apex-tools
work=target/m05-netd/apex-tools
prior=target/store/apex/863dc66e3054683623daf7abdcd0666657bf32564271ffa794bc2381dbc0192f
projection=target/store/apex/437dbb6eb1a27bf20c95713d8cc0b5188271b112a252a390d147ead4c00245a4
if [ ! -d "$projection" ]; then
    python3 -I "$tools/tethering.py" "$work" "$RESOLVED_XML" "$ASSETS" "$CLASS_PATHS" "$prior"
fi
python3 -I "$tools/check_tethering.py" "$work" "$RESOLVED_XML" "$projection"
```

O módulo 352090000 conserva o APK r1 assinado da projeção anterior, inclui `etc/compatconfig/connectivity-platform-compat-config.xml` original da imagem pinada (AET-170), três JARs de boot e o service-connectivity.jar standalone do diagnóstico, os dois protobufs do classpath, oito bibliotecas do fechamento da referência, o JNI seletivo e o manifesto. O APK Google fica fora da montagem. O contêiner usa o AndroidManifest e a política de rótulos r1. A receita substitui o versionamento provisório do manifesto pelo valor da sessão. O inventário de permissões inclui somente os caminhos publicados. Os arquivos de carga têm dono e grupo 1000, modo 0644. Diretórios aninhados têm dono 0, grupo 2000 e modo 0755, exceto lost+found. Rótulos das bibliotecas e suas permissões são verificados separadamente.

A montagem é uma fixture local, sem equivalência binária com o Soong e sem autorização de distribuição. O NOTICE identifica a composição de diagnóstico. Continuam de fora TetheringNext, Cronet, executáveis de rede, clatd, netbpfload, ot-daemon, objetos BPF, scripts init e bibliotecas fora do fechamento. Nenhuma concessão IP, NAT, Thread, compartilhamento de conexão, serviço de resolução de nomes ou suporte à rede celular é inferido desses recursos. O controle de rede e a presença Binder do resolvedor continuam no netd compartilhado.

### ModuleMetadata do produto AOSP

Na autoridade de aplicativos já inicializada, execute `python3 -I tests/fixtures/aosp-profile/module_metadata.py`. A receita verifica as ferramentas e os arquivos de [ModuleMetadata r1](https://android.googlesource.com/platform/packages/modules/ModuleMetadata/+/android-15.0.0_r1/), aplica o manifest_fixer do Soong com SDK 35 e hasCode=false, compila os dois recursos e assina com o papel testkey existente. Verifica os digests antes e depois de assinar, o certificado, o alinhamento, a ausência de DEX e de permissões implícitas. Os hashes assinados são próprios da autoridade de testes. Não rotacione as chaves para recompor esta prova.

O argumento `--module-metadata` do perfil persistente projeta o objeto do CAS em `/product/app/ModuleMetadata/ModuleMetadata.apk`. O APK selecionado pelo framework é com.android.modulemetadata. O manifesto aponta para android.content.pm.MODULE_METADATA. O XML distribuído no r1 é um catálogo sem entradas. Ele não substitui o inventário de APEX nem o catálogo Google do AVD, que tem 41 registros. A prova não declara equivalência de conteúdo nem um build Soong integral.

### FusedLocation do Android 15 r1

A fase 600 consulta um serviço de sistema habilitado antes do desbloqueio. A receita usa o manifesto, a string padrão e as quatro classes de packages/FusedLocation do AOSP, sem alterar a seleção de provedores. A fixture omite traduções e a otimização do Soong. A biblioteca compartilhada e seu XML vêm da imagem de referência fixada, com hashes próprios. O APK do AVD serve somente à comparação.

Com a autoridade de plataforma inicializada e dex2jar do build do Shell disponível, use uma pasta privada com os dois arquivos abaixo. FRAMEWORK contém framework.jar e framework-location.jar da mesma captura usada pelo Shell.

```sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb -s "$serial" pull /system/framework/com.android.location.provider.jar "$REFERENCE/"
adb -s "$serial" pull /system/etc/permissions/com.android.location.provider.xml "$REFERENCE/"
python3 -I tests/fixtures/aosp-profile/fused_location.py --jdk "$JDK21" --framework "$FRAMEWORK" --reference "$REFERENCE"
```

O CAS reutiliza o APK sem assinatura pelo SHA-256 revisto. A assinatura v3 é da identidade de plataforma local porque o manifesto exige android.uid.system. A projeção em system/priv-app mantém os serviços não exportados. O APK não substitui um provedor GPS ou de rede e a fixture não faz solicitações ao Core Location.

### JNI cliente de NetworkUtils na HOME

A projeção 863dc66e… acrescenta ao inventário 266ad55a… apenas `lib64/libframework-connectivity-jni.so` da referência Android 15 ARM64. O identificador anterior permanece no CAS. O cliente recebe os JNI originais de NetworkUtils e TrafficStats, a configuração de namespaces verificada e os JARs autorizados da sessão. O servidor usa seu próprio subconjunto das bibliotecas do mesmo módulo. A consulta de rede por processo não cria um vínculo de rede, não fornece IP e não altera o proxy do macOS. [Provas](../../../tasks/evidencias/030-binder-system-server.tsv)

### Produto headless sem provedor de papel de parede

Usar a autoridade local já provisionada e os mesmos fontes e ferramentas fixados. Compilar com `python3 tests/fixtures/aosp-profile/build.py build --no-wallpaper`. O AAPT2 sobrepõe apenas config_enableWallpaperService. O perfil experimental usa o framework assinado e a política MAC desse produto, com os demais pacotes do perfil integral, cada qual ainda fixado por hash. Não copiar o APK por cima de um produto publicado.

Comparar as duas tabelas com `aapt2 dump resources`. Somente o booleano 0x01110183 deve mudar. O valor de config_checkWallpaperAtBoot permanece true. Os identificadores, o signatário e os controles de prontidão devem ser preservados. O ensaio vale para produtos sem papel de parede. Aplicações que o exijam precisam de outro perfil e de prova própria.
