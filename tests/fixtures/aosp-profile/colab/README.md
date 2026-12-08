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

### Célula para o notebook já aberto

A célula abaixo troca a revisão do checkout **da receita Aether** usado no notebook anterior e executa somente o plano no workspace AOSP existente. O download do SDK, quando necessário, usa a revisão e o SHA-256 registrados acima.

```python
import subprocess
from pathlib import Path

repo = Path('/content/aether-m05-recipe-b6b135a')
revision = 'e3295a06c9e4d4d23e546aee83c45cac767b10b8'
def git(*args):
    return subprocess.run(['git', '-C', repo, *args], check=True)

git('diff', '--quiet', 'HEAD', '--')
git('fetch', '--depth=1', 'https://github.com/DIMAAGR/Aether.git', revision)
git('checkout', '--detach', revision)
script = repo / 'tests/fixtures/aosp-profile/colab/build.sh'
def stage(name):
    subprocess.run([script, name], check=True)
stage('plan')
```

Quando o plano termina com sucesso, o log com as ações previstas aparece em `MyDrive/Aether/m05-r1/plan-<hash>.log`. O log com timestamp contém a saída da etapa, inclusive em caso de falha. `stage('build')` usa a mesma receita e os mesmos intermediários.
