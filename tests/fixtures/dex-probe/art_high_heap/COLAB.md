# Compilar a APEX experimental no Colab

Use um runtime CPU Linux x86-64. O checkout, as ferramentas, `out` e a extração da APEX usam `/content/aether-art-r1` no SSD do Colab. O Drive recebe arquivos de checkpoint e os resultados auditados da build. Os 226 GiB livres informados comportam a estimativa anterior do checkout reduzido, de 65–85 GiB incluindo saída e margem. Com 12 GiB de RAM, acompanhe a pressão efetiva durante as etapas. [Estimativa e origem do manifesto](../../../../docs/research/art-mainline-build.md) · [Limites de sessão e de I/O do Colab](https://research.google.com/colaboratory/faq.html)

O manifesto inicial tem **234 projetos**. Ele cruza o `master-art` histórico com `android-15.0.0_r1`, omite o Bazel de Darwin e inclui os pins da fixture, as dependências nativas diretas de Bionic e `com.android.i18n`. Preserva as revisões do ART e do libcore, os três patches e o produto `module_arm64` com 16 KiB. Essa seleção é o ponto de partida da prova de dependências com `m -j2 nothing`. O fechamento do grafo e a APEX completa ainda aguardam execução no Colab. [Manifesto r1](https://android.googlesource.com/platform/manifest/+/2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4/default.xml) · [Dependências de libc no r1](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/libc/Android.bp) · [Módulo ART r1](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/build/apex/Android.bp)

## Preparação

No Mac, na raiz do repositório, exporte a receita do commit que contém este arquivo.

```sh
git archive -o /tmp/aether-art-r1-recipe.tar HEAD:tests/fixtures/dex-probe/art_high_heap
```

No notebook, monte o Drive e envie o arquivo uma vez. Para uma sessão nova, basta montar o Drive e reutilizar a cópia persistente da mesma receita. Use a mesma versão dos scripts para retomar checkpoints.

```python
from google.colab import drive, files

drive.mount('/content/drive')
files.upload()  # aether-art-r1-recipe.tar
```

```bash
%%bash
set -e
mkdir -p /content/drive/MyDrive/Aether/art-r1
cp -n /content/aether-art-r1-recipe.tar /content/drive/MyDrive/Aether/art-r1/recipe.tar
mkdir -p /content/aether-art-recipe
tar -xf /content/drive/MyDrive/Aether/art-r1/recipe.tar -C /content/aether-art-recipe
uname -sm
df -h /content /content/drive/MyDrive
free -h
```

Para sessões seguintes, execute a célula Bash a partir do `mkdir` de `/content/aether-art-recipe`. O script usa Git, Python 3, Bash, cURL e ferramentas GNU disponíveis no Linux. Ele baixa localmente somente o launcher `repo` versionado e verifica seu SHA-256 e o commit do Repo. O JDK, o Ninja, o Clang e as ferramentas Android vêm do recorte r1.

## Sincronização, grafo e build

Execute cada etapa em uma célula Bash própria. O wrapper registra RAM disponível, swap, métricas de cgroup quando expostas, espaço de ambos os volumes e tamanho de `.repo` e `out`. Os logs ficam em `/content/aether-art-r1/state`. `repo sync` usa profundidade 1, dois jobs e fetch da revisão selecionada. Soong, Ninja e o frontend Go usam dois jobs ou threads, com uma ação de alto consumo por vez.

```bash
%%bash
/content/aether-art-recipe/colab.sh sync
```

```bash
%%bash
/content/aether-art-recipe/colab.sh graph
```

O grafo verifica os commits de ART, libcore e `sources.lock`, confirma a aplicação exata da série e valida a configuração de 16 KiB e a seleção de fontes do ART. Se o Soong indicar um projeto ausente, identifique o módulo e o caminho exato no r1, registre a razão e rode `colab.sh sync <caminho-no-r1>`, seguido de `graph`. O gerador aceita apenas caminhos que constam no r1. As adições acumulam localmente e constam no manifesto salvo. A falha do grafo deve continuar visível até as dependências serem resolvidas.

```bash
%%bash
AETHER_BUILD_WINDOW=90m /content/aether-art-recipe/colab.sh build
```

A build usa `m -j2 apps_only dist deapexer`. O alvo experimental é `out/dist/com.android.art.apex`. `deapexer` e seus extratores são ferramentas do host usadas na auditoria. A receita fixa os inputs, o timestamp e o número de build. Reprodutibilidade byte a byte entre diferentes imagens Colab ainda precisa de comparação.

## Retomada

- `sync` grava um checkpoint de fontes depois de sincronizar. Se atingir `AETHER_SYNC_WINDOW` (padrão `2h`), tenta preservar o progresso e retorna `124`. Depois de restaurar uma sincronização parcial, rode `sync` novamente.
- `build` grava um checkpoint de `out` após sucesso ou ao atingir `AETHER_BUILD_WINDOW`, quando a etapa encerra com `124`. Reserve tempo extra para transferir e verificar o checkpoint antes de a sessão expirar. Com o workspace local ainda ativo, repita `build` para continuar pelo Ninja. Em falha comum, `colab.sh save out` preserva manualmente o que ficou depois de a build parar.
- O checkpoint de fontes preserva checkout e `.repo`, sem `out`. O checkpoint de saída preserva `out`, os logs e a árvore ART já adaptada com os timestamps de arquivo usados pelo Ninja. Ele é vinculado ao SHA-256 do manifesto resolvido. Cada checkpoint é dividido em partes de até 2 GiB com checksums e marcador `complete` escrito por último. A restauração verifica o conjunto inteiro antes da extração. Uma sessão interrompida durante a cópia ainda pode usar o checkpoint completo anterior.
- Para controlar a quota, mantenha o checkpoint completo de fontes de que `out` depende e o último `out` verificado. O script conserva as gerações anteriores. Os diretórios de checkpoint e artefatos ficam sob `MyDrive/Aether/art-r1/<hash-da-receita>/`.

Em uma sessão nova, restaure o checkpoint de fontes e, se disponível, o de saída correspondente. Os caminhos exibidos por `sync` e `build` são os argumentos abaixo. Restaure em `/content/aether-art-r1`, que o script cria com o mesmo caminho absoluto. Se tiver apenas fontes completas, rode `graph` antes de `build`.

```bash
%%bash
set -e
/content/aether-art-recipe/colab.sh restore '/content/drive/MyDrive/Aether/art-r1/<hash>/sources-<id>'
/content/aether-art-recipe/colab.sh restore '/content/drive/MyDrive/Aether/art-r1/<hash>/out-<id>'
```

## Auditoria antes da integração

```bash
%%bash
/content/aether-art-recipe/colab.sh audit
```

Valide `sha256.txt` na pasta `artifacts-*`. Ela contém a APEX, os manifestos e `elf-audit.tar.gz`, com os hashes do payload, relatórios por ELF e logs. O script exige `lib64/libart.so` em ELF64 AArch64 com a mensagem diagnóstica exclusiva do patch interpretado. Verifica W^X, alinhamento e congruência dos `PT_LOAD` ARM64 para 16 KiB. As listagens registram `DT_NEEDED`, SONAME, versões de símbolos, relocações, TLS, notas e pontos de x18, `TPIDR_EL0` e `svc`. Revise esses contratos e os consumidores recompilados contra a AET-022 antes da admissão pelo runner. A prova no Mac usa o Bionic e os namespaces originais e mantém separado o resultado de execução DEX. [AET-022](../../../../tasks/022-artefatos-art.md) · [AET-023](../../../../tasks/023-dex-interpretado.md)

## Verificação da receita

O Repo v2.54 aceitou o manifesto e listou 234 projetos. A aplicação repetida dos patches sobre o ART pinado manteve a árvore Git `f1ad748216822d97bd1e78fba70bdf653b2a1a7f`. Em uma fixture local, a retomada preservou o índice, os symlinks e os timestamps e rejeitou um manifesto divergente e um fragmento corrompido. A baseline convencional do Mac passou 131/131. O sync completo, o grafo, a build e os checkpoints no Drive real aguardam execução no Colab.
