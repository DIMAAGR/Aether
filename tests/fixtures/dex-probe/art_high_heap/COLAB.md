# Compilar a APEX experimental no Colab

Use um runtime CPU Linux x86-64. O checkout, as ferramentas, `out` e a extração da APEX usam `/content/aether-art-r1` no SSD do Colab. O Drive recebe arquivos de checkpoint e os resultados auditados da build. A estimativa do checkout reduzido, com saída e margem, é de 65 a 85 GiB, e o runtime informou 226 GiB livres. A receita detecta ou recebe os recursos de CPU e RAM. Acompanhe a pressão de memória registrada pelas métricas de cada etapa. [Estimativa e origem do manifesto](../../../../docs/research/art-mainline-build.md) · [Limites de sessão e de I/O do Colab](https://research.google.com/colaboratory/faq.html)

A receita em [`colab/`](colab) atende duas composições. O perfil `export` reproduz a seleção do export auditado: **233 projetos**, com Bionic e i18n em fonte. O perfil `mainline` usa **227 projetos**. Ele cruza o `master-art` histórico com `android-15.0.0_r1`, omite o Bazel de Darwin e usa os snapshots oficiais de Bionic e i18n em `prebuilts/runtime`, fixado em `8aeb37cca394ce39c1311744c60960cbd466aa77`. Os dois perfis preservam as revisões do ART e do libcore, a série de patches e o produto `module_arm64` com 16 KiB. Os componentes do Bionic executados no Mac continuam sendo os arquivos originais da referência. [Proveniência do export](../../../../tasks/023-dex-interpretado.md#apex-produzida-no-colab) · [Manifesto r1](https://android.googlesource.com/platform/manifest/+/2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4/default.xml) · [Módulo ART r1](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/build/apex/Android.bp)

O checkpoint [`recipe.tar`](https://drive.google.com/file/d/1B-ZNfafvyaOjIm8ZsoG-viUFWGgL2uk7/view) preserva a receita que gerou o export de 233 projetos. As pastas `colab_export/` e `colab_delta/` guardam, congelados, os scripts do export e da recompilação incremental. Seus SHA-256 coincidem com os inventários registrados e reproduzem as identidades dos checkpoints antigos. A receita Mainline anterior saiu da raiz desta pasta e continua no histórico Git, em `eee8bf7`. [Hashes e escopo](../../../../tasks/evidencias/023-art-procfs-threads.txt)

## Receita configurável

`colab/colab.sh <comando> [opções]` executa `sync`, `graph`, `build`, `audit`, `save sources|out` e `restore <checkpoint>`. A receita separa quatro dados:

| Dado | Conteúdo | Efeito |
| --- | --- | --- |
| Identidade dos insumos | `colab/build.env`, `colab/profiles/<perfil>.env`, gerador do manifesto, `sources.lock` e patches | Nomeia `MyDrive/Aether/art-r1/<identidade>/`. Mudá-la separa os checkpoints. |
| Versão da receita | `colab.sh`, `build-apex.sh`, `resources.py`, `identity.py`, `metrics.py`, `restore_check.py`, `audit-apex.sh` e os aliases do perfil | Registrada no workspace, nos checkpoints e nos relatórios. Não invalida saídas. |
| Configuração operacional | Paralelismo, compressão, janelas e orçamento de RAM | Registrada em cada relatório e checkpoint. Não entra em nenhum hash. |
| Formato de checkpoint | 1: `part-*`, `parts.sha256` e `complete`. 2: o mesmo, mais `checkpoint.json` | Os dois usam tar POSIX e fluxo gzip. A restauração aceita ambos. |

As duas identidades seguem a convenção das receitas anteriores, o SHA-256 da listagem `sha256sum` com caminhos relativos. Em um workspace, `state/inputs.sha256` contém essa listagem e `state/recipe.json` registra perfil, identidade, versão e formato. `colab/profiles/<perfil>.aliases` lista os checkpoints de receitas anteriores aceitos pelo perfil:

| Relação | Significado | Tipos |
| --- | --- | --- |
| `same` | Mesmos insumos de build com outra orquestração. O grafo validado continua válido. | `sources`, `out` |
| `prefix` | Prefixo da série de patches. A restauração descarta o grafo validado. `graph` aplica o restante. | `sources`, `out` |
| `migrate` | Outra seleção de fontes. Só fontes. Rode `sync --local-only` antes de `graph`. | `sources` |

| Perfil | Identidade | Aliases |
| --- | --- | --- |
| `export` | `04bbade57ec919382be70b4a2fd79882dfc4e1827a572b01df0132374025056e` | `27028454…` (`colab_delta`, `same`), `b19f0c30…` (`colab_export`, `prefix`) |
| `mainline` | `56de87d28c7390c9714d6aca79383ad527b5432b3d79b9411bdce1f9b9ed1b5d` | `0f945a09…` (`eee8bf7`, `same`), `610b3cbb…` (`57eabd3`, `prefix`), `b19f0c30…` (`colab_export`, `migrate`) |

Ao iniciar, a receita compara o SHA-256 de `state/inputs.sha256` com a identidade própria e os aliases. Em uma correspondência, adota o workspace, regrava a listagem e `recipe.json` e passa a salvar na pasta própria. Uma identidade desconhecida é recusada. Os checkpoints antigos são só lidos. `python3 colab/test_recipe.py` recalcula as identidades legadas a partir de `colab_export/`, `colab_delta/` e dos commits `57eabd3` e `eee8bf7`.

### Recursos

Sem `--auto`, cada opção omitida usa o valor da receita original. Com `--auto`, as omitidas são derivadas do host, e as informadas prevalecem. CPUs efetivas são a afinidade do processo limitada pela cota `cpu.max` do cgroup. A memória total é o menor valor entre `/proc/meminfo` e `memory.max`. A disponível é o menor valor entre `MemAvailable` e o limite menos o uso, descontado `inactive_file`.

| Opção | Sem `--auto` | Com `--auto` |
| --- | --- | --- |
| `--jobs N` | 2 | Menor valor entre as CPUs efetivas e o orçamento ÷ 2 GiB |
| `--ram TAM` | Sem orçamento | Memória disponível menos a reserva |
| `--memory-reserve TAM` | Não se aplica | O maior valor entre 2 GiB e 10% da memória total |
| `--highmem-jobs N` | 1 | Orçamento ÷ 10 GiB, entre 1 e `--jobs` |
| `--go-procs N` | 2 | CPUs efetivas |
| `--sync-jobs N` | 2 | Menor valor entre as CPUs efetivas e 8 |
| `--compression gzip\|pigz` | `gzip` | `pigz` se estiver instalado |
| `--compression-jobs N` | 1 | CPUs efetivas, com `pigz` |
| `--compression-level N` | 1 | 1 |
| `--window DUR` | `sync` 2h, `build` 90m | Igual. `AETHER_SYNC_WINDOW` e `AETHER_BUILD_WINDOW` continuam aceitos. |

`--jobs` vai para `m -j`, `--highmem-jobs` para `NINJA_HIGHMEM_NUM_JOBS`, `--go-procs` para `GOMAXPROCS` e `--sync-jobs` para `repo sync -j`. Os custos de 2 GiB por ação e 10 GiB por ação highmem são heurísticas conservadoras. Os picos medidos devem calibrá-las. A validação recusa valores fora de faixa, `--highmem-jobs` explícito acima de `--jobs`, `--ram` menor que 1 GiB ou acima da memória total e reserva maior ou igual à memória total. Os avisos aparecem no stderr e no relatório. Sem `pigz`, a compressão volta para `gzip`. Se o host não for detectado, os padrões conservadores se mantêm. Para 8 vCPUs, 50 GiB e 48 GiB disponíveis, `--auto` resulta em reserva de 5 GiB, orçamento de 43 GiB, 8 jobs, 4 highmem, `GOMAXPROCS=8` e 8 jobs de sync. Para 2 vCPUs e 12 GiB, resulta nos valores originais 2, 1 e 2.

```sh
colab/colab.sh build --auto --dry-run
colab/colab.sh build --jobs 8 --ram 45G --highmem-jobs 4 --go-procs 8 \
    --compression pigz --compression-jobs 8 --window 90m
```

`--dry-run` imprime perfil, identidade, versão, pasta de checkpoints, relação do workspace, aliases, a invocação efetiva e a configuração com a origem de cada valor. Ele sai antes de verificar o ambiente Linux, criar diretórios ou tomar o lock. Roda também no bash 3.2 do macOS. `pigz` é opcional e produz o mesmo fluxo gzip. Em uma sessão própria, instale-o antes da receita com `apt-get -qq install pigz`. A restauração usa `pigz -dc` quando disponível e `gzip -dc` nos demais casos.

A hipótese de que mudar só o paralelismo não reconstrói saídas já compatíveis ainda depende da build no Colab. Com o mesmo grafo, a profundidade do pool highmem e o `-j` não alteram as linhas de comando que o Ninja registra. O relatório de `build` mede as ações executadas e as saídas novas no `.ninja_log`.

### Métricas

Cada etapa grava em `state/metrics/<etapa>-<UTC>.*`, e a cópia vai para `art-r1/<identidade>/metrics/`:

- log com o horário de cada linha e as ações do soong_ui;
- amostras de memória a cada 2 s, com recursos e espaço em disco a cada 30 s;
- linhas do `.ninja_log` antes da etapa;
- `recipe.json` e `config.json`;
- JSON final com status, tempo total, ações por fase do Ninja, saídas novas no `.ninja_log`, pico de `MemTotal − MemAvailable`, de swap e do cgroup, receita e configuração efetiva.

As ações vêm do progresso do soong_ui, no formato `[ 39% 56/142 17m48s remaining] ação`. O total pode diminuir durante a mesma invocação do Ninja, quando ele descarta trabalho. Uma nova fase começa só quando o contador volta. Até a versão `ee12d98b…` da receita, o padrão não aceitava a estimativa de tempo. O relatório da build de 6 dez. 2026 registrou 3 ações, contra 80/80 no log, e o reprocessamento do log real resulta em 80.

`sync`, `graph`, `build` e `audit` mantêm `state/<etapa>.log` e `state/<etapa>.resources.log` para `audit-apex.sh`, que continua inalterado. `save` e `restore` são etapas medidas próprias, e o tempo de compilação não inclui a cópia do checkpoint. Os checkpoints novos excluem `state/metrics`, que muda enquanto o tar lê. Cada checkpoint grava `complete` por último, depois de conferir o fluxo, os checksums e `checkpoint.json`.

## Preparação

No Mac, na raiz do repositório, exporte a receita do commit que contém este arquivo e anote identidade e versão.

```sh
git archive -o /tmp/aether-art-colab.tar HEAD:tests/fixtures/dex-probe/art_high_heap
shasum -a 256 /tmp/aether-art-colab.tar
python3 tests/fixtures/dex-probe/art_high_heap/colab/identity.py export | head -2
```

No notebook, monte o Drive e envie o arquivo uma vez. A célula grava a receita com o prefixo do próprio SHA-256 e nunca sobrescreve uma cópia existente.

```python
from google.colab import drive, files
import hashlib, pathlib

drive.mount('/content/drive')
(name, data), = files.upload().items()  # aether-art-colab.tar
digest = hashlib.sha256(data).hexdigest()
stored = pathlib.Path(f'/content/drive/MyDrive/Aether/art-r1/recipe-colab-{digest[:12]}.tar')
if not stored.exists():
    with open(stored.with_name(stored.name + '.partial'), 'xb') as partial:
        partial.write(data)
    stored.with_name(stored.name + '.partial').rename(stored)
print(stored, digest)
```

```bash
%%bash
set -e
recipe=/content/aether-art-colab
mkdir -p "$recipe"
tar -xf /content/drive/MyDrive/Aether/art-r1/recipe-colab-<prefixo>.tar -C "$recipe"
"$recipe/colab/colab.sh" sync --profile mainline --auto --dry-run
uname -sm; nproc; free -h; df -h /content /content/drive/MyDrive
```

Em sessões seguintes, monte o Drive e execute apenas a célula Bash. O script usa Git, Python 3, Bash, cURL e ferramentas GNU disponíveis no Linux. Ele baixa localmente somente o launcher `repo` versionado e verifica seu SHA-256 e o commit do Repo. O JDK, o Ninja, o Clang e as ferramentas Android vêm do recorte r1. Depois do primeiro comando, o perfil fica em `state/recipe.json` e `--profile` passa a ser opcional.

### Atualizar o checkout de 234 projetos

A primeira execução no Colab completou o sync e chegou à análise do Soong. O `runtime-module-host-exports` do checkout de Bionic pedia `linkerconfig`, disponível no recorte apenas como `cc_prebuilt_binary`. O gerador de snapshots tentou convertê-lo em `binaryDecorator` e abortou em `cc/binary_sdk_member.go:129`. Os avisos de `nsjail` e RAM precederam essa falha. [Exportação em Bionic](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/apex/Android.bp#99) · [Exportação pré-compilada](https://android.googlesource.com/platform/prebuilts/runtime/+/8aeb37cca394ce39c1311744c60960cbd466aa77/mainline/runtime/host-exports/Android.bp#30) · [Conversão no Soong](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/cc/binary_sdk_member.go#123)

Com o SSD da primeira execução ainda disponível, execute a célula abaixo. Ela atualiza o manifesto, reutiliza os projetos já transferidos e publica um checkpoint de fontes sob a identidade `mainline`. O Repo só retira checkouts excluídos que estejam limpos. Se a sessão original expirou, primeiro restaure o checkpoint `sources-*` da receita `c2d3c65`. O perfil aceita esse checkpoint de fontes pela relação `migrate`, com verificação de SHA-256. Outputs da receita anterior precisam ser regenerados com o novo grafo. Se o checkpoint antigo era parcial, rode `sync` sem `--local-only`.

```bash
%%bash
set -e
/content/aether-art-colab/colab/colab.sh sync --profile mainline --local-only --auto
/content/aether-art-colab/colab/colab.sh graph --auto
```

## Sincronização, grafo e build

Execute cada etapa em uma célula Bash própria. `repo sync` usa profundidade 1 e fetch da revisão selecionada. Os jobs do sync, do Ninja e do frontend Go seguem a configuração efetiva, impressa no início de cada etapa e registrada no relatório.

```bash
%%bash
/content/aether-art-colab/colab/colab.sh sync --profile mainline --auto
```

```bash
%%bash
/content/aether-art-colab/colab/colab.sh graph --auto
```

O grafo verifica os commits de ART e libcore, os pins de fontes do perfil e, no perfil `mainline`, `prebuilts/runtime`. Confirma a aplicação exata da série e valida a configuração de 16 KiB e a seleção de fontes do ART. Se o Soong indicar um projeto ausente, identifique o módulo e o caminho exato no r1 e registre a razão. Depois rode `colab.sh sync <caminho-no-r1>` e, em seguida, `graph`. As adições acumulam localmente e constam no manifesto salvo. A falha do grafo deve continuar visível até as dependências serem resolvidas.

```bash
%%bash
/content/aether-art-colab/colab/colab.sh build --auto --window 90m
```

A build usa `m apps_only dist deapexer`. O alvo experimental é `out/dist/com.android.art.apex`. `deapexer` e seus extratores são ferramentas do host usadas na auditoria. A receita fixa os inputs, o timestamp e o número de build. Reprodutibilidade byte a byte entre diferentes imagens Colab ainda precisa de comparação.

## Retomada

- `sync` grava um checkpoint de fontes depois de sincronizar. Se atingir a janela (padrão `2h`), tenta preservar o progresso e retorna `124`. Depois de restaurar uma sincronização parcial, rode `sync` novamente.
- `build` grava um checkpoint de `out` após sucesso ou ao atingir a janela, quando a etapa encerra com `124`. Reserve tempo extra para transferir e verificar o checkpoint antes de a sessão expirar. Com o workspace local ainda ativo, repita `build` para continuar pelo Ninja. Em falha comum, `colab.sh save out` preserva manualmente o que ficou depois de a build parar.
- O checkpoint de fontes preserva checkout e `.repo`, sem `out`. O checkpoint de saída preserva `out`, os logs e a árvore ART já adaptada, com os timestamps de arquivo usados pelo Ninja. Ele é vinculado ao SHA-256 do manifesto resolvido. Cada checkpoint é dividido em partes de até 2 GiB, com checksums e o marcador `complete` escrito por último. A restauração verifica o conjunto inteiro antes da extração. Uma sessão interrompida durante a cópia ainda pode usar o checkpoint completo anterior. O nível e o número de threads da compressão não mudam a compatibilidade.
- Para controlar a quota, mantenha o checkpoint completo de fontes de que `out` depende e o último `out` verificado. O script conserva as gerações anteriores. Os diretórios de checkpoint, artefatos e métricas ficam sob `MyDrive/Aether/art-r1/<identidade>/`.

Em uma sessão nova, restaure o checkpoint de fontes e, se disponível, o de saída correspondente. Os caminhos exibidos por `sync` e `build` são os argumentos abaixo. Eles podem pertencer à identidade própria ou a um alias do perfil. Restaure em `/content/aether-art-r1`, que o script cria com o mesmo caminho absoluto. Se tiver apenas fontes completas, rode `graph` antes de `build`.

```bash
%%bash
set -e
/content/aether-art-colab/colab/colab.sh restore --profile mainline '/content/drive/MyDrive/Aether/art-r1/<identidade>/sources-<id>'
/content/aether-art-colab/colab/colab.sh restore '/content/drive/MyDrive/Aether/art-r1/<identidade>/out-<id>'
```

## Auditoria antes da integração

```bash
%%bash
/content/aether-art-colab/colab/colab.sh audit
```

Valide `sha256.txt` na pasta `artifacts-*`. Ela contém a APEX, os manifestos e `elf-audit.tar.gz`, com os hashes do payload, relatórios por ELF e logs. A receita acrescenta `recipe.json`, `config.json` e `inputs.sha256` à pasta, fora de `sha256.txt`. O script exige `lib64/libart.so` em ELF64 AArch64 com a mensagem diagnóstica exclusiva do patch interpretado. Verifica W^X, alinhamento e congruência dos `PT_LOAD` ARM64 para 16 KiB. As listagens registram `DT_NEEDED`, SONAME, versões de símbolos, relocações, TLS, notas e pontos de x18, `TPIDR_EL0` e `svc`. Revise esses contratos e os consumidores recompilados contra a AET-022 antes da admissão pelo runner. A prova no Mac usa o Bionic e os namespaces originais e mantém separado o resultado de execução DEX. [AET-022](../../../../tasks/022-artefatos-art.md) · [AET-023](../../../../tasks/023-dex-interpretado.md)

## Verificação da receita

A aplicação repetida dos patches sobre o ART pinado manteve a árvore Git `f1ad748216822d97bd1e78fba70bdf653b2a1a7f`. Em fixtures locais, o Repo v2.54 migrou o manifesto com `-l`, preservou o índice adaptado do ART e retirou um projeto excluído sem alterações locais. A restauração verificou os hashes, aceitou as fontes da receita anterior e recusou seu `out`. O comparador dos manifestos confirmou que a revisão só retira sete entradas. A baseline do Mac passou 131/131. O grafo corrigido e a build ainda precisam da prova em Colab.

`python3 tests/fixtures/dex-probe/art_high_heap/colab/test_recipe.py` roda no Mac, sem Linux, Drive ou AOSP. Ele cobre os padrões, `--auto` com `/proc` e cgroup simulados, validação e recuo para `gzip`. Reproduz as identidades legadas dos aliases e confere a equivalência de `build.env` com os scripts congelados. Também executa `--dry-run` no bash 3.2, confirmando que nada é gravado, e testa o resumo das métricas. O caminho real depende de bash 5, GNU tar, `flock` e Drive, por isso a primeira execução ocorre no Colab.

## Recompilação incremental com a correção do bitmap

O patch 0004 altera somente `runtime/gc/space/space.cc`. A receita `colab_delta/` deriva do export auditado de 233 projetos e mantém sua seleção de fontes, Bionic em fonte e os pins. Em relação a `colab_export/`, há três mudanças. A identidade inclui o 0004. `restore` aceita checkpoints `sources` e `out` da identidade do export, `b19f0c30…`, e descarta o grafo validado que veio no estado restaurado. `build-apex.sh` reconhece um prefixo aplicado da série e aplica só os patches restantes com `git apply --index`. A composição de 227 projetos não reaproveita esse `out`. [Diferenças e prova da retomada](../../../../tasks/evidencias/023-bitmap-consumidores.txt)

O índice restaurado tem os patches 0001 a 0003. O grafo aplica 0004, e o Ninja deve recompilar a unidade em `libart-runtime`, religar `libart.so` e reempacotar e assinar a APEX. Os demais arquivos do `out` mantêm seus timestamps. O perfil `export` de `colab/` tem os mesmos insumos de `colab_delta/` e o aceita como `same`.

Resultado em 6 dez. 2026, com 8 vCPUs e 50 GiB, pelo perfil `export` e `--auto`, com jobs 8, highmem 2 e pigz. O grafo levou 62 s e a build 141,7 s, com Soong em 02:17, Ninja em 80/80 e 80 linhas novas no `.ninja_log`. O pico de RAM foi de 5,80 GiB na build e de 9,40 GiB no grafo. O save levou 81,1 s e a auditoria 31,9 s, todas as etapas com status 0. A APEX `d07ebc31…` difere da anterior só nas duas `libart.so`, e as pastas preexistentes do Drive ficaram idênticas. [Admissão no Mac](../../../../tasks/023-dex-interpretado.md#apex-com-o-0004)

### Montar a receita no Mac

A partir da raiz do repositório, no commit que contém este arquivo, monte a receita em um diretório plano. `measure.sh` não entra na identidade da receita. O SHA-256 dele fica registrado em cada relatório de métricas.

```sh
r=tests/fixtures/dex-probe/art_high_heap
tar -cf /tmp/aether-art-r1-recipe-delta.tar \
    -C "$r/colab_delta" colab.sh build-apex.sh measure.sh \
    -C ../colab_export mainline-manifest.py \
    -C .. audit-apex.sh sources.lock 0001-reference-layout.patch \
    0002-owned-arena.patch 0003-interpreted-profile.patch 0004-large-object-bitmap-base.patch
shasum -a 256 /tmp/aether-art-r1-recipe-delta.tar
```

### Células do Colab

Use uma sessão nova, com runtime CPU Linux x86-64. Execute cada célula separadamente. As células nunca escrevem em `recipe.tar`, `recipe-mainline.tar` ou nas pastas de outras identidades. A pasta do export `b19f0c30…` só é lida. A preparação registra um inventário dessas pastas e a exportação exige que ele continue idêntico. As células 1 a 4 usam `colab_delta/` e gravam em `art-r1/27028454…`. As células 5 a 10 adotam a receita configurável depois da restauração e gravam em `art-r1/04bbade5…`.

`measure.sh` grava em `/content/aether-art-r1/state/metrics` o log com timestamps, as ações do soong_ui, as amostras de memória a cada 2 s e um JSON por etapa. O JSON registra o tempo total e o tempo de compilação, sem a cópia do checkpoint. Registra também as ações por fase do Ninja, as saídas novas no `.ninja_log` e o pico de RAM usada (`MemTotal − MemAvailable`), além do pico de swap e de `memory.peak` do cgroup quando exposto.

#### 1. Drive e receita

```python
from google.colab import drive, files
import hashlib, pathlib

drive.mount('/content/drive')
stored = pathlib.Path('/content/drive/MyDrive/Aether/art-r1/recipe-delta-27028454.tar')
if not stored.exists():
    (name, data), = files.upload().items()  # aether-art-r1-recipe-delta.tar
    partial = stored.with_name(stored.name + '.partial')
    partial.write_bytes(data)
    partial.rename(stored)
print(stored, hashlib.sha256(stored.read_bytes()).hexdigest())
```

Compare o SHA-256 impresso com o do Mac. Se a receita mudar, use outro nome em vez de sobrescrever o arquivo.

#### 2. Preparação

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
delta_id=27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff
recipe=/content/aether-art-delta
metrics=/content/aether-art-r1/state/metrics
[[ ! -e /content/aether-art-r1/aosp && ! -e $recipe ]] || { echo 'use uma sessão nova do Colab' >&2; exit 2; }
mkdir -p "$recipe" "$metrics"
tar -xf "$art_r1/recipe-delta-27028454.tar" -C "$recipe"
identity=$(cd "$recipe" && sha256sum colab.sh build-apex.sh mainline-manifest.py audit-apex.sh \
    sources.lock 000[1234]-*.patch | sha256sum | cut -d ' ' -f1)
[[ $identity == "$delta_id" ]] || { echo "identidade inesperada: $identity" >&2; exit 2; }
sha256sum "$recipe"/* | tee "$metrics/recipe.sha256"
find "$art_r1" -path "$art_r1/$delta_id" -prune -o -type f -printf '%P\t%s\t%T@\n' |
    sort > "$metrics/preserved-before.tsv"
printf 'arquivos preservados: %s\n' "$(wc -l < "$metrics/preserved-before.tsv")"
uname -sm; nproc; free -h; df -h /content /content/drive/MyDrive
```

#### 3. Localizar os checkpoints do export

A célula escolhe o checkpoint `out` completo mais recente da identidade do export e o checkpoint `sources` completo mais recente anterior a ele. Os dois precisam de `complete` com identidade e tipo corretos e de `parts.sha256` com todas as partes presentes. Os caminhos exatos ficam impressos e gravados em `checkpoints.env`.

```bash
%%bash
set -euo pipefail
export_id=b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a
export_dir=/content/drive/MyDrive/Aether/art-r1/$export_id
metrics=/content/aether-art-r1/state/metrics
stamp() { local name=${1##*/}; name=${name#*-}; printf '%s' "${name:0:16}"; }
latest() {
    local kind=$1 before=${2:-} dir
    while IFS= read -r dir; do
        [[ -z $before || $(stamp "$dir") < $before ]] || continue
        [[ -f $dir/complete && -f $dir/parts.sha256 ]] || continue
        mapfile -t header < "$dir/complete"
        [[ ${#header[@]} == 3 && ${header[0]} == "$export_id" && ${header[1]} == "$kind" ]] || continue
        (cd "$dir" && awk '{print $2}' parts.sha256 | xargs -r ls > /dev/null) || continue
        printf '%s\n' "$dir"
        return 0
    done < <(find "$export_dir" -maxdepth 1 -type d -name "$kind-*" | sort -r)
    return 1
}
out=$(latest out || true)
sources=$(latest sources "${out:+$(stamp "$out")}")
printf 'SOURCES=%q\nOUT=%q\n' "$sources" "$out" | tee "$metrics/checkpoints.env"
for dir in "$sources" ${out:+"$out"}; do
    printf '%s: %s partes, %s bytes\n' "${dir##*/}" "$(wc -l < "$dir/parts.sha256")" \
        "$(stat -c %s "$dir"/part-* | awk '{n += $1} END {print n}')"
done
[[ -n $out ]] || echo 'AVISO: sem checkpoint out completo. A build será completa.' >&2
```

#### 4. Restauração

```bash
%%bash
set -euo pipefail
recipe=/content/aether-art-delta
metrics=/content/aether-art-r1/state/metrics
source "$metrics/checkpoints.env"
"$recipe/measure.sh" restore-sources "$recipe/colab.sh" restore "$SOURCES"
if [[ -n $OUT ]]; then
    "$recipe/measure.sh" restore-out "$recipe/colab.sh" restore "$OUT"
    cd /content/aether-art-r1/aosp
    # O out restaurado precisa ser o que gerou a APEX auditada no Mac.
    sha256sum out/dist/com.android.art.apex | tee "$metrics/restored-apex.sha256"
    grep -q '^b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943 ' "$metrics/restored-apex.sha256"
    [[ $(git -C art write-tree) == f1ad748216822d97bd1e78fba70bdf653b2a1a7f ]]
    echo 'out do export conferido: APEX b86ebeae… e ART com 0001-0003'
fi
```

### Migração para a receita configurável

Adote a receita configurável depois de a célula 4 terminar. A restauração em andamento continua com `colab_delta/` e não precisa ser repetida. Ao terminar, o workspace tem `state/inputs.sha256` da identidade `27028454…`, nenhum grafo validado e o índice do ART com 0001 a 0003. O perfil `export` adota esse workspace pela relação `same`. Nenhum checkpoint existente é alterado. As saídas novas ficam em `art-r1/04bbade5…`. As células 5 a 8 da versão anterior deste guia continuam disponíveis como recuo em `git show 756e1bb:tests/fixtures/dex-probe/art_high_heap/COLAB.md`. `colab_delta/colab.sh` não verifica a identidade do workspace e regrava a própria listagem ao iniciar.

No Mac, gere o tar e anote o SHA-256, a identidade e a versão, como em [Preparação](#preparação).

#### 5. Receita configurável

```python
from google.colab import files
import hashlib, pathlib

(name, data), = files.upload().items()  # aether-art-colab.tar
digest = hashlib.sha256(data).hexdigest()
stored = pathlib.Path(f'/content/drive/MyDrive/Aether/art-r1/recipe-colab-{digest[:12]}.tar')
if not stored.exists():
    with open(stored.with_name(stored.name + '.partial'), 'xb') as partial:
        partial.write(data)
    stored.with_name(stored.name + '.partial').rename(stored)
print(stored, digest)
```

Compare o SHA-256 impresso com o do Mac.

#### 6. Adoção sem efeitos

Use esta célula quando as restaurações da célula 4 terminarem com status 0. Se o tar falhar com `Directory renamed before its status could be extracted`, use a [célula 6R](#6r-restauração-interrompida-no-overlayfs). A célula confere que nenhuma etapa da receita está ativa e extrai a receita em um diretório novo. Grava as opções usadas pelas células 7 e 8 e executa `--dry-run`. Exige que o workspace seja reconhecido como `same` de `colab_delta`. Nada no workspace ou no Drive é alterado além do diretório da receita e dos arquivos de métricas.

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
recipe=/content/aether-art-colab
metrics=/content/aether-art-r1/state/metrics
flock -n /content/aether-art-r1/lock true || { echo 'uma etapa da receita ainda está ativa' >&2; exit 2; }
source "$metrics/checkpoints.env"
for stage in restore-sources ${OUT:+restore-out}; do
    report=$(ls "$metrics/$stage"-*.json 2>/dev/null | sort | tail -n 1 || true)
    [[ -n $report ]] && python3 -c 'import json, sys; sys.exit(json.load(open(sys.argv[1]))["status"])' "$report" ||
        { echo "restauração $stage ausente ou com falha" >&2; exit 2; }
done
tarball=$(ls "$art_r1"/recipe-colab-*.tar | sort | tail -n 1)
[[ ! -e $recipe ]] || { echo "$recipe já existe; use outro diretório" >&2; exit 2; }
mkdir -p "$recipe"
tar -xf "$tarball" -C "$recipe"
sha256sum "$tarball" | tee "$metrics/recipe-colab.sha256"
printf '%s\n' --profile export --auto > "$metrics/colab-options.txt"
mapfile -t opts < "$metrics/colab-options.txt"
"$recipe/colab/colab.sh" build "${opts[@]}" --window 90m --dry-run | tee "$metrics/colab-dry-run.txt"
grep -q '^Workspace: /content/aether-art-r1 (same sources,out colab_delta)$' "$metrics/colab-dry-run.txt" ||
    { echo 'workspace não reconhecido como colab_delta' >&2; exit 2; }
```

Se houver mais de um `recipe-colab-*.tar`, troque `tarball` pelo caminho impresso na célula 5. Confira no dry-run a identidade `04bbade5…`, a versão anotada no Mac e a configuração. Para fixar valores, troque `--auto` em `colab-options.txt` pelas opções explícitas.

#### 6R. Restauração interrompida no OverlayFS

Em 6 dez. 2026, as duas extrações da célula 4 terminaram com status 2 do GNU tar 1.35 em OverlayFS e a mensagem `Directory renamed before its status could be extracted`. O GNU tar adia modo e mtime de cada diretório até o fim da extração. Antes de aplicá-los, confere se o dispositivo e o inode do diretório continuam os mesmos. No OverlayFS, o inode pode mudar, e o tar recusa o status desse diretório e sai com 2. Os arquivos já foram escritos. Como `colab.sh` roda com `set -e`, `restore()` parou no tar e não executou três passos: `git -C art add -A` depois de `out`, a remoção do grafo validado sem o 0004 e a regravação de `inputs.sha256`. [GNU tar: delayed set stat](https://git.savannah.gnu.org/cgit/tar.git/tree/src/extract.c?h=release_1_35)

As quatro células abaixo substituem a célula 6 nesse caso. Elas não repetem a restauração, não apagam `out` e não executam `sync`. Cada código de saída é conferido. A falha é classificada linha a linha e preservada em `state/metrics/restore-incident/` e no Drive. A reconciliação usa `colab/restore_check.py`:

1. Relê o fluxo de cada checkpoint e grava um membro por linha.
2. Confere no disco tipo, tamanho, modo, mtime em nanossegundos, destino de symlinks e hardlinks.
3. Aplica apenas o status de diretório que o tar deixou de aplicar.

Diferenças de tamanho ou mtime em arquivos sob `.git` ou `.repo` são toleradas e relatadas, porque leituras como `git status` reescrevem o índice. Qualquer outra diferença impede a finalização. O status de diretório é a única diferença reparada.

##### 6R.1. Preservar a falha e conferir o estado intermediário

Só leitura no workspace, exceto pela instalação de `pigz` no sistema e pelos registros em `restore-incident/`.

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
delta_dir=$art_r1/27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff
root=/content/aether-art-r1
metrics=$root/state/metrics
incident=$metrics/restore-incident
flock -n "$root/lock" true || { echo 'uma etapa da receita ainda está ativa' >&2; exit 2; }
source "$metrics/checkpoints.env"
[[ -n $SOURCES && -n $OUT ]] || { echo 'checkpoints.env sem SOURCES e OUT' >&2; exit 2; }
mkdir -p "$incident"
: > "$incident/summary.txt"
for stage in restore-sources restore-out; do
    report=$(ls "$metrics/$stage"-*.json 2>/dev/null | sort | tail -n 1 || true)
    log=${report%.json}.log
    [[ -n $report && -f $log ]] || { echo "relatório ou log de $stage ausente" >&2; exit 2; }
    status=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["status"])' "$report")
    cut -f2- "$log" > "$incident/$stage.output.txt"
    { grep -E ': Directory renamed before its status could be extracted$' "$incident/$stage.output.txt" || true; } |
        sed -E 's/^tar: (.*): Directory renamed before its status could be extracted$/\1/' |
        sort -u > "$incident/$stage.directories.txt"
    # Toda linha precisa ser explicada: o cabeçalho da receita e as duas mensagens do tar.
    { grep -v -E -e '^Checkpoints: ' \
        -e '^tar: .*: Directory renamed before its status could be extracted$' \
        -e '^tar: Exiting with failure status due to previous errors$' \
        "$incident/$stage.output.txt" || true; } > "$incident/$stage.unclassified.txt"
    printf '%s: status %s, %s diretórios sem status, %s linhas não classificadas\n' "$stage" "$status" \
        "$(wc -l < "$incident/$stage.directories.txt")" "$(wc -l < "$incident/$stage.unclassified.txt")" |
        tee -a "$incident/summary.txt"
    [[ $status == 2 ]] || { echo "$stage: status $status inesperado" >&2; exit 2; }
    grep -qx 'tar: Exiting with failure status due to previous errors' "$incident/$stage.output.txt" ||
        { echo "$stage: o status 2 não veio do tar" >&2; exit 2; }
    [[ ! -s $incident/$stage.unclassified.txt ]] || { cat "$incident/$stage.unclassified.txt" >&2; exit 2; }
    cp "$report" "$log" "$incident/"
done
cd "$root/aosp"
{
    printf 'inputs.sha256: %s\n' "$(sha256sum < "$root/state/inputs.sha256" | cut -d ' ' -f1)"
    printf 'graph.sha256: %s\n' "$(cat "$root/state/graph.sha256" 2>/dev/null || echo ausente)"
    printf 'manifesto: %s\n' "$(sha256sum < "$root/state/manifest.resolved.xml" | cut -d ' ' -f1)"
    printf 'manifesto do out: %s\n' "$(sed -n 3p "$OUT/complete")"
    printf 'art HEAD: %s\n' "$(git -C art rev-parse HEAD)"
    printf 'art índice: %s\n' "$(git -C art write-tree)"
    printf 'apex: %s\n' "$(sha256sum < out/dist/com.android.art.apex | cut -d ' ' -f1)"
} | tee "$incident/state-before.txt"
value() { sed -n "s/^$1: //p" "$incident/state-before.txt"; }
case $(value inputs.sha256) in
    b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a|27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff) ;;
    *) echo 'inputs.sha256 de receita desconhecida' >&2; exit 2 ;;
esac
[[ $(value manifesto) == "$(value 'manifesto do out')" ]]
[[ $(value 'art HEAD') == bebbc3cc49f2d9d5420197df0a336fbc3fcbea40 ]]
[[ $(value 'art índice') == f1ad748216822d97bd1e78fba70bdf653b2a1a7f ]]
[[ $(value apex) == b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943 ]]
command -v pigz > /dev/null || apt-get -qq install -y pigz > "$incident/pigz-install.log" 2>&1
pigz --version 2>&1 | tee -a "$incident/summary.txt"
dest=$delta_dir/restore-incident-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$dest" && cp -r "$incident"/. "$dest"/
echo "estado intermediário conferido; evidência em $dest"
```

##### 6R.2. Receita, opções e dry-run

Com 8 vCPUs e 50 GiB, as opções usam 8 jobs e `GOMAXPROCS=8`. O orçamento declarado é de 36 GiB, com 2 ações highmem, abaixo dos 43 GiB que `--auto` calcularia. Os checkpoints novos usam `pigz -1` com 8 threads. O orçamento valida a combinação de jobs, mas não limita a memória do processo. O pico medido fica no relatório da build.

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
recipe=/content/aether-art-colab
metrics=/content/aether-art-r1/state/metrics
tarball=$(ls "$art_r1"/recipe-colab-*.tar | sort | tail -n 1)
[[ ! -e $recipe ]] || { echo "$recipe já existe; use outro diretório" >&2; exit 2; }
mkdir -p "$recipe"
tar -xf "$tarball" -C "$recipe"
sha256sum "$tarball" | tee "$metrics/recipe-colab.sha256"
printf '%s\n' --profile export --jobs 8 --ram 36G --highmem-jobs 2 --go-procs 8 --sync-jobs 8 \
    --compression pigz --compression-jobs 8 --compression-level 1 > "$metrics/colab-options.txt"
mapfile -t opts < "$metrics/colab-options.txt"
"$recipe/colab/colab.sh" build "${opts[@]}" --window 90m --dry-run 2>&1 | tee "$metrics/colab-dry-run.txt"
grep -qE '^Workspace: /content/aether-art-r1 \((prefix sources,out colab_export|same sources,out colab_delta)\)$' \
    "$metrics/colab-dry-run.txt" || { echo 'workspace não reconhecido' >&2; exit 2; }
grep -q '"compression": "pigz"' "$metrics/colab-dry-run.txt" || { echo 'pigz não selecionado' >&2; exit 2; }
! grep -q '^aviso:' "$metrics/colab-dry-run.txt" || { echo 'revise os avisos acima' >&2; exit 2; }
```

Com `inputs.sha256` do export, a relação esperada é `prefix sources,out colab_export`. Com a listagem da receita delta, é `same sources,out colab_delta`.

##### 6R.3. Conferir a extração contra os checkpoints

A célula não altera o workspace. Ela relê os dois checkpoints do Drive com `pigz -dc`, que confere o CRC do fluxo gzip, e grava os manifestos fora do workspace, em `/content/aether-restore-check`. O `out` foi extraído depois das fontes e sobrescreveu `aosp/art` e `state`. Por isso, a comparação das fontes ignora esses dois prefixos, que são conferidos pelo manifesto de `out` e, na célula seguinte, pela árvore Git do ART.

```bash
%%bash
set -euo pipefail
root=/content/aether-art-r1
recipe=/content/aether-art-colab
metrics=$root/state/metrics
incident=$metrics/restore-incident
check=/content/aether-restore-check
flock -n "$root/lock" true || { echo 'uma etapa da receita ainda está ativa' >&2; exit 2; }
source "$metrics/checkpoints.env"
mkdir -p "$check"
for kind in out sources; do
    if [[ $kind == out ]]; then dir=$OUT; else dir=$SOURCES; fi
    start=$(date +%s)
    set +e
    cat "$dir"/part-* | pigz -dc | python3 "$recipe/colab/restore_check.py" manifest > "$check/$kind.manifest.jsonl"
    status="${PIPESTATUS[*]}"
    set -e
    [[ $status == '0 0 0' ]] || { echo "$kind: leitura do checkpoint falhou ($status)" >&2; exit 2; }
    printf '%s: %s membros lidos em %s s\n' "$kind" "$(wc -l < "$check/$kind.manifest.jsonl")" \
        "$(( $(date +%s) - start ))" | tee -a "$incident/summary.txt"
done
sha256sum "$check"/*.manifest.jsonl | tee -a "$incident/summary.txt"
fatal=0
python3 "$recipe/colab/restore_check.py" compare --root "$root" --manifest "$check/out.manifest.jsonl" \
    --report "$incident/compare-out-before.json" > /dev/null || fatal=1
python3 "$recipe/colab/restore_check.py" compare --root "$root" --manifest "$check/sources.manifest.jsonl" \
    --skip aosp/art --skip state --report "$incident/compare-sources-before.json" > /dev/null || fatal=1
python3 - "$incident" <<'PY' | tee -a "$incident/summary.txt"
import json, sys
from pathlib import Path
incident = Path(sys.argv[1])
for kind in ("out", "sources"):
    report = json.loads((incident / f"compare-{kind}-before.json").read_text())
    renamed = len((incident / f"restore-{kind}.directories.txt").read_text().split())
    print(f"{kind}: {report['membros']} membros, diferenças {report['diferencas']}, "
          f"diretórios citados pelo tar {renamed}, fatais {report['fatais']}")
    for category in report["fatais"]:
        print(f"  {category}: {report['amostras'][category]}")
PY
(( fatal == 0 )) || { echo 'diferenças fatais: não finalize; preserve o workspace e analise' >&2; exit 2; }
```

##### 6R.4. Finalizar a restauração interrompida

A célula executa só os passos que `restore()` não alcançou e os confere antes de gravar. O índice do ART é primeiro reconstruído em uma cópia e precisa produzir a árvore `f1ad748…`, com 0001 a 0003, sem arquivos não rastreados. Só então o índice real é atualizado, com o original preservado. O grafo validado sem o 0004 é guardado e removido. O status adiado dos diretórios é aplicado na ordem da extração, fontes e depois `out`. Ao final, a comparação só pode relatar metadados Git tolerados. O checkpoint `out` também contém `state/graph.sha256`. A comparação final o exclui nominalmente, porque a própria célula o retirou, e exige a cópia idêntica em `restore-incident/graph.sha256.removed`. A versão anterior desta célula removia o arquivo e depois o comparava, o que produzia `ausente` como diferença fatal artificial.

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
delta_dir=$art_r1/27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff
root=/content/aether-art-r1
recipe=/content/aether-art-colab
metrics=$root/state/metrics
incident=$metrics/restore-incident
check=/content/aether-restore-check
check_tool=$recipe/colab/restore_check.py
expected=f1ad748216822d97bd1e78fba70bdf653b2a1a7f
flock -n "$root/lock" true || { echo 'uma etapa da receita ainda está ativa' >&2; exit 2; }
for kind in out sources; do
    python3 -c 'import json, sys; sys.exit(bool(json.load(open(sys.argv[1]))["fatais"]))' \
        "$incident/compare-$kind-before.json" || { echo "execute 6R.3 sem diferenças fatais" >&2; exit 2; }
done
cd "$root/aosp"
index=$(cd art && realpath "$(git rev-parse --git-path index)")
cp -p "$index" "$incident/art-index.before"
trial=$(mktemp "$check/art-index.XXXXXX")
cp "$index" "$trial"
GIT_INDEX_FILE=$trial git -C art add -A
tree=$(GIT_INDEX_FILE=$trial git -C art write-tree)
[[ $tree == "$expected" ]] || { echo "o disco produz a árvore $tree, não $expected" >&2; exit 2; }
[[ -z $(GIT_INDEX_FILE=$trial git -C art ls-files --others --exclude-standard) ]]
GIT_INDEX_FILE=$trial git -C art diff --quiet
rm -f "$trial"
git -C art add -A
[[ $(git -C art write-tree) == "$expected" ]]
git -C art diff --quiet
graph_skip=()
if [[ -e $root/state/graph.sha256 ]]; then
    cp -p "$root/state/graph.sha256" "$incident/graph.sha256.removed"
    cmp "$root/state/graph.sha256" "$incident/graph.sha256.removed"
    rm "$root/state/graph.sha256"
fi
if [[ -e $incident/graph.sha256.removed ]]; then
    # Retirado acima e preservado como evidência; ausente de propósito.
    graph_skip=(--skip state/graph.sha256)
fi
python3 "$check_tool" apply-dirs --root "$root" --manifest "$check/sources.manifest.jsonl" \
    --skip aosp/art --skip state | tee "$incident/apply-dirs.jsonl"
python3 "$check_tool" apply-dirs --root "$root" --manifest "$check/out.manifest.jsonl" | tee -a "$incident/apply-dirs.jsonl"
python3 "$check_tool" compare --root "$root" --manifest "$check/out.manifest.jsonl" "${graph_skip[@]}" \
    --report "$incident/compare-out-after.json" > /dev/null
python3 "$check_tool" compare --root "$root" --manifest "$check/sources.manifest.jsonl" \
    --skip aosp/art --skip state --report "$incident/compare-sources-after.json" > /dev/null
python3 - "$incident" <<'PY' | tee -a "$incident/summary.txt"
import json, sys
from pathlib import Path
incident = Path(sys.argv[1])
for kind in ("out", "sources"):
    report = json.loads((incident / f"compare-{kind}-after.json").read_text())
    print(f"{kind} depois: diferenças {report['diferencas']}")
    if report["fatais"] or report["reparaveis"]:
        sys.exit(f"{kind}: restam diferenças {report['fatais'] + report['reparaveis']}")
PY
dest=$delta_dir/restore-incident-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$dest" && cp -r "$incident"/. "$dest"/
echo "restauração finalizada; evidência em $dest"
```

Depois desta célula, siga para a célula 7. A primeira execução real adota o workspace como `prefix` de `colab_export` e imprime `Run graph to apply the remaining patches before build.`.

`colab.sh restore` continua tratando qualquer status diferente de zero do tar como falha. Em uma nova restauração no mesmo OverlayFS, repita as células 6R.1, 6R.3 e 6R.4 em vez de ignorar o status. Nesse caso, ajuste em 6R.1 o cabeçalho esperado da receita usada.

#### 7. Grafo

```bash
%%bash
set -euo pipefail
recipe=/content/aether-art-colab
metrics=/content/aether-art-r1/state/metrics
mapfile -t opts < "$metrics/colab-options.txt"
"$recipe/colab/colab.sh" graph "${opts[@]}"
cd /content/aether-art-r1
grep 'ART com .* patches. Aplicando:' state/graph.log || echo 'nenhum patch pendente'
[[ $(git -C aosp/art write-tree) == b3f13f49b5e988cd46f692420bef4afd593415db ]]
echo 'ART com 0001-0004'
```

A primeira execução real adota o workspace. Após a célula 6, imprime `Workspace adotado de colab_delta, mesmos insumos.`. Após a 6R, imprime a adoção de `colab_export`. Com o `out` do export, a linha esperada é `ART com 3 patches. Aplicando: …0004-large-object-bitmap-base.patch`.

#### 8. Compilação

```bash
%%bash
set -euo pipefail
recipe=/content/aether-art-colab
metrics=/content/aether-art-r1/state/metrics
mapfile -t opts < "$metrics/colab-options.txt"
"$recipe/colab/colab.sh" build "${opts[@]}" --window 90m
```

Se a janela esgotar, a etapa retorna `124` depois de salvar `out`. Execute a mesma célula de novo para o Ninja continuar. Cada execução gera os relatórios `build-*.json` e `save-*.json`.

#### 9. Auditoria

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
export_dir=$art_r1/b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a
recipe=/content/aether-art-colab
metrics=/content/aether-art-r1/state/metrics
"$recipe/colab/colab.sh" audit
identity=$(python3 -c 'import json; print(json.load(open("/content/aether-art-r1/state/recipe.json"))["identidade_insumos"])')
new=$(find "$art_r1/$identity" -maxdepth 1 -type d -name 'artifacts-*' | sort | tail -n 1)
old=
for list in "$export_dir"/artifacts-*/sha256.txt; do
    if grep -qx 'b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943  com.android.art.apex' "$list"; then
        old=${list%/sha256.txt}
        break
    fi
done
[[ -n $old && -n $new ]] || { echo 'artifacts do export ou da nova build ausentes' >&2; exit 2; }
printf 'NEW_ARTIFACTS=%q\nOLD_ARTIFACTS=%q\nNEW_IDENTITY=%q\n' "$new" "$old" "$identity" | tee "$metrics/artifacts.env"
payload() { tar -xzOf "$1/elf-audit.tar.gz" ./payload.sha256; }
diff <(payload "$old") <(payload "$new") > "$metrics/payload.diff" || true
awk '/^[<>]/ {print $3}' "$metrics/payload.diff" | sort -u | tee "$metrics/payload-changed.txt"
if [[ $(cat "$metrics/payload-changed.txt") == ./lib64/libart.so ]]; then
    echo 'payload: só lib64/libart.so mudou'
else
    echo 'ATENÇÃO: o payload difere além de lib64/libart.so. Investigar antes da admissão.' >&2
fi
```

#### 10. Exportação

O inventário posterior exclui as pastas `27028454…` e `04bbade5…` e o tar da receita enviado na célula 5, os três criados depois da célula 2. Todo o restante deve continuar idêntico.

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
delta_id=27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff
metrics=/content/aether-art-r1/state/metrics
source "$metrics/artifacts.env"
cd "$NEW_ARTIFACTS"
sha256sum -c sha256.txt
find "$art_r1" \( -path "$art_r1/$delta_id" -o -path "$art_r1/$NEW_IDENTITY" \) -prune -o \
    -type f ! -path "$art_r1/recipe-colab-*.tar" -printf '%P\t%s\t%T@\n' |
    sort > "$metrics/preserved-after.tsv"
cmp "$metrics/preserved-before.tsv" "$metrics/preserved-after.tsv"
echo 'receita original, APEX anterior e checkpoints existentes intactos'
zip=Aether-ART-HighHeap-delta.zip
[[ ! -e $zip && ! -e metrics.tar.gz ]] || { echo 'exportação já existe nesta pasta' >&2; exit 2; }
python3 - "$zip" <<'PY'
import sys, zipfile
names = ["com.android.art.apex", "manifest.resolved.xml", "selection.xml", "elf-audit.tar.gz", "sha256.txt"]
with zipfile.ZipFile(sys.argv[1], "x", zipfile.ZIP_DEFLATED) as z:
    for name in names:
        z.write(name)
PY
tar -czf metrics.tar.gz -C "$metrics/.." metrics -C "$NEW_ARTIFACTS" recipe.json config.json inputs.sha256
sha256sum "$zip" metrics.tar.gz | tee export.sha256
python3 -c 'import glob, json
for f in sorted(glob.glob("/content/aether-art-r1/state/metrics/*.json")):
    d = json.load(open(f))
    if "memoria" not in d:
        continue
    m, c = d["memoria"], d.get("configuracao", {}).get("efetivo", {})
    print(d["execucao"], "status", d["status"], "tempo", d.get("segundos_compilacao", d["segundos_totais"]), "s",
          "ações", d["acoes_ninja_executadas"], "pico RAM", m["pico_ram_usada_kib"], "KiB",
          "jobs", c.get("jobs", "-"), "highmem", c.get("highmem_jobs", "-"), d["soong"])'
```

```python
from google.colab import files
import pathlib, re

env = pathlib.Path('/content/aether-art-r1/state/metrics/artifacts.env').read_text()
folder = pathlib.Path(re.search(r"^NEW_ARTIFACTS=(.*)$", env, re.M).group(1).strip("'\""))
for name in ('Aether-ART-HighHeap-delta.zip', 'metrics.tar.gz', 'export.sha256'):
    files.download(str(folder / name))
```

O ZIP tem os cinco nomes que `art-high-heap-apex.py` lê. As métricas, a receita e a configuração ficam fora dele, em `metrics.tar.gz`. No Mac, compare o payload com a APEX `b86ebeae…`. Sem `libartd.so` no payload auditado, a expectativa é que, entre os 87 arquivos, só `lib64/libart.so` mude. A assinatura do contêiner e a árvore AVB também mudam. Qualquer outra diferença precisa de explicação antes da admissão. A admissão atualiza o hash da APEX e o sítio x18 em `art-high-heap-apex.py`, o inventário x18 de `library.rs`, a geometria em `art-images.tsv` e o mapa de `art_sweep.py`.
