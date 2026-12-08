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
