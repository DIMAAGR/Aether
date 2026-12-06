# Compilar a APEX experimental no Colab

Use um runtime CPU Linux x86-64. O checkout, as ferramentas, `out` e a extração da APEX usam `/content/aether-art-r1` no SSD do Colab. O Drive recebe arquivos de checkpoint e os resultados auditados da build. Os 226 GiB livres informados comportam a estimativa anterior do checkout reduzido, de 65–85 GiB incluindo saída e margem. Com 12 GiB de RAM, acompanhe a pressão efetiva durante as etapas. [Estimativa e origem do manifesto](../../../../docs/research/art-mainline-build.md) · [Limites de sessão e de I/O do Colab](https://research.google.com/colaboratory/faq.html)

O manifesto desta receita tem **227 projetos**. Ele cruza o `master-art` histórico com `android-15.0.0_r1`, omite o Bazel de Darwin e usa os snapshots oficiais de Bionic e i18n em `prebuilts/runtime`, fixado em `8aeb37cca394ce39c1311744c60960cbd466aa77`. Preserva as revisões do ART e do libcore, os três patches e o produto `module_arm64` com 16 KiB. O export completo recebido para a AET-023 registrou **233 projetos**, incluindo Bionic em fonte, e três scripts com digests diferentes desta receita. Os componentes do Bionic executados no Mac continuam sendo os arquivos originais da referência. [Proveniência do export](../../../../tasks/023-dex-interpretado.md#apex-produzida-no-colab) · [Manifesto r1](https://android.googlesource.com/platform/manifest/+/2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4/default.xml) · [Módulo ART r1](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/build/apex/Android.bp)


O checkpoint [`recipe.tar`](https://drive.google.com/file/d/1B-ZNfafvyaOjIm8ZsoG-viUFWGgL2uk7/view) preserva a receita que gerou o export de 233 projetos. Para reproduzir esse export, extraia o tar em um diretório próprio. A pasta `colab_export/` guarda os três scripts que diferem da receita atual. Seus SHA-256 coincidem com o inventário do Colab. [Hashes e escopo](../../../../tasks/evidencias/023-art-procfs-threads.txt)

## Preparação

No Mac, na raiz do repositório, exporte a receita do commit que contém este arquivo.

```sh
git archive -o /tmp/aether-art-r1-recipe-mainline.tar HEAD:tests/fixtures/dex-probe/art_high_heap
```

No notebook, monte o Drive e envie o arquivo uma vez. Para uma sessão nova, basta montar o Drive e reutilizar a cópia persistente da mesma receita.

```python
from google.colab import drive, files

drive.mount('/content/drive')
files.upload()  # aether-art-r1-recipe-mainline.tar
```

```bash
%%bash
set -e
mkdir -p /content/drive/MyDrive/Aether/art-r1
cp /content/aether-art-r1-recipe-mainline.tar /content/drive/MyDrive/Aether/art-r1/recipe-mainline.tar
mkdir -p /content/aether-art-recipe
tar -xf /content/drive/MyDrive/Aether/art-r1/recipe-mainline.tar -C /content/aether-art-recipe
uname -sm
df -h /content /content/drive/MyDrive
free -h
```

Para sessões seguintes, execute a célula Bash a partir do `mkdir` de `/content/aether-art-recipe`. O script usa Git, Python 3, Bash, cURL e ferramentas GNU disponíveis no Linux. Ele baixa localmente somente o launcher `repo` versionado e verifica seu SHA-256 e o commit do Repo. O JDK, o Ninja, o Clang e as ferramentas Android vêm do recorte r1.

### Atualizar o checkout de 234 projetos

A primeira execução no Colab completou o sync e chegou à análise do Soong. O `runtime-module-host-exports` do checkout de Bionic pedia `linkerconfig`, disponível no recorte apenas como `cc_prebuilt_binary`. O gerador de snapshots tentou convertê-lo em `binaryDecorator` e abortou em `cc/binary_sdk_member.go:129`. Os avisos de `nsjail` e RAM precederam essa falha. [Exportação em Bionic](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/apex/Android.bp#99) · [Exportação pré-compilada](https://android.googlesource.com/platform/prebuilts/runtime/+/8aeb37cca394ce39c1311744c60960cbd466aa77/mainline/runtime/host-exports/Android.bp#30) · [Conversão no Soong](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-15.0.0_r1/cc/binary_sdk_member.go#123)

Com o SSD da primeira execução ainda disponível, extraia a receita nova pela célula anterior e execute a célula abaixo. Ela atualiza o manifesto, reutiliza os projetos já transferidos e publica um checkpoint de fontes sob a nova identidade. O Repo só retira checkouts excluídos que estejam limpos. Se a sessão original expirou, primeiro restaure o checkpoint `sources-*` da receita `c2d3c65`. O conversor aceita esse checkpoint de fontes com verificação de SHA-256. Outputs da receita anterior precisam ser regenerados com o novo grafo. Se o checkpoint antigo era parcial, rode `sync` sem `--local-only`.

```bash
%%bash
set -e
/content/aether-art-recipe/colab.sh sync --local-only
/content/aether-art-recipe/colab.sh graph
```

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

O grafo verifica os commits de ART, libcore, `prebuilts/runtime` e os pins de fontes usados no perfil Mainline, confirma a aplicação exata da série e valida a configuração de 16 KiB e a seleção de fontes do ART. Se o Soong indicar um projeto ausente, identifique o módulo e o caminho exato no r1, registre a razão e rode `colab.sh sync <caminho-no-r1>`, seguido de `graph`. As adições acumulam localmente e constam no manifesto salvo. A falha do grafo deve continuar visível até as dependências serem resolvidas.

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

A aplicação repetida dos patches sobre o ART pinado manteve a árvore Git `f1ad748216822d97bd1e78fba70bdf653b2a1a7f`. Em fixtures locais, o Repo v2.54 migrou o manifesto com `-l`, preservou o índice adaptado do ART e retirou um projeto excluído sem alterações locais. A restauração verificou os hashes, aceitou as fontes da receita anterior e recusou seu `out`. O comparador dos manifestos confirmou que a revisão só retira sete entradas. A baseline do Mac passou 131/131. O grafo corrigido e a build ainda precisam da prova em Colab.

## Recompilação incremental com a correção do bitmap

O patch 0004 altera somente `runtime/gc/space/space.cc`. A receita `colab_delta/` deriva do export auditado de 233 projetos e mantém sua seleção de fontes, Bionic em fonte e os pins. Em relação a `colab_export/`, há três mudanças. A identidade inclui o 0004. `restore` aceita checkpoints `sources` e `out` da identidade do export, `b19f0c30…`, e descarta o grafo validado que veio no estado restaurado. `build-apex.sh` reconhece um prefixo aplicado da série e aplica só os patches restantes com `git apply --index`. A receita corrente de 227 projetos usa outra composição e não reaproveita esse `out`. [Diferenças e prova da retomada](../../../../tasks/evidencias/023-bitmap-consumidores.txt)

O índice restaurado tem os patches 0001 a 0003. O grafo aplica 0004, e o Ninja deve recompilar a unidade em `libart-runtime`, religar `libart.so` e reempacotar e assinar a APEX. Os demais arquivos do `out` mantêm seus timestamps. Os checkpoints novos ficam sob a identidade `27028454…`, separados dos logs e saídas do primeiro export.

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

Use uma sessão nova, com runtime CPU Linux x86-64. Execute cada célula separadamente. As células nunca escrevem em `recipe.tar`, `recipe-mainline.tar` ou nas pastas de outras identidades. A pasta do export `b19f0c30…` só é lida. A preparação registra um inventário dessas pastas e a exportação exige que ele continue idêntico. As saídas novas ficam em `art-r1/27028454…`.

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

#### 5. Grafo

```bash
%%bash
set -euo pipefail
recipe=/content/aether-art-delta
"$recipe/measure.sh" graph "$recipe/colab.sh" graph
cd /content/aether-art-r1
grep 'ART com .* patches. Aplicando:' state/graph.log || echo 'nenhum patch pendente'
[[ $(git -C aosp/art write-tree) == b3f13f49b5e988cd46f692420bef4afd593415db ]]
echo 'ART com 0001-0004'
```

Com o `out` do export, a linha esperada é `ART com 3 patches. Aplicando: …0004-large-object-bitmap-base.patch`.

#### 6. Compilação

```bash
%%bash
set -euo pipefail
recipe=/content/aether-art-delta
AETHER_BUILD_WINDOW=90m "$recipe/measure.sh" build "$recipe/colab.sh" build
```

Se a janela esgotar, a etapa retorna `124` depois de salvar `out`. Execute a mesma célula de novo para o Ninja continuar. Cada execução gera seu próprio relatório `build-*.json`.

#### 7. Auditoria

```bash
%%bash
set -euo pipefail
export_dir=/content/drive/MyDrive/Aether/art-r1/b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a
delta_dir=/content/drive/MyDrive/Aether/art-r1/27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff
recipe=/content/aether-art-delta
metrics=/content/aether-art-r1/state/metrics
"$recipe/measure.sh" audit "$recipe/colab.sh" audit
new=$(find "$delta_dir" -maxdepth 1 -type d -name 'artifacts-*' | sort | tail -1)
old=
for list in "$export_dir"/artifacts-*/sha256.txt; do
    if grep -qx 'b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943  com.android.art.apex' "$list"; then
        old=${list%/sha256.txt}
        break
    fi
done
[[ -n $old && -n $new ]] || { echo 'artifacts do export ou da nova build ausentes' >&2; exit 2; }
printf 'NEW_ARTIFACTS=%q\nOLD_ARTIFACTS=%q\n' "$new" "$old" | tee "$metrics/artifacts.env"
payload() { tar -xzOf "$1/elf-audit.tar.gz" ./payload.sha256; }
diff <(payload "$old") <(payload "$new") > "$metrics/payload.diff" || true
awk '/^[<>]/ {print $3}' "$metrics/payload.diff" | sort -u | tee "$metrics/payload-changed.txt"
if [[ $(cat "$metrics/payload-changed.txt") == ./lib64/libart.so ]]; then
    echo 'payload: só lib64/libart.so mudou'
else
    echo 'ATENÇÃO: o payload difere além de lib64/libart.so. Investigar antes da admissão.' >&2
fi
```

#### 8. Exportação

```bash
%%bash
set -euo pipefail
art_r1=/content/drive/MyDrive/Aether/art-r1
delta_id=27028454ec12cdb849178f94e35e5187f7d57cf8a3ec1d56326f17806c3779ff
metrics=/content/aether-art-r1/state/metrics
source "$metrics/artifacts.env"
cd "$NEW_ARTIFACTS"
sha256sum -c sha256.txt
find "$art_r1" -path "$art_r1/$delta_id" -prune -o -type f -printf '%P\t%s\t%T@\n' |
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
tar -C "$metrics/.." -czf metrics.tar.gz metrics
sha256sum "$zip" metrics.tar.gz | tee export.sha256
python3 -c 'import glob, json
for f in sorted(glob.glob("/content/aether-art-r1/state/metrics/*.json")):
    d = json.load(open(f)); m = d["memoria"]
    print(d["execucao"], "status", d["status"], "compilação", d["segundos_compilacao"], "s",
          "ações", d["acoes_ninja_executadas"], "pico RAM", m["pico_ram_usada_kib"], "KiB", d["soong"])'
```

```python
from google.colab import files
import pathlib, re

env = pathlib.Path('/content/aether-art-r1/state/metrics/artifacts.env').read_text()
folder = pathlib.Path(re.search(r"^NEW_ARTIFACTS=(.*)$", env, re.M).group(1).strip("'\""))
for name in ('Aether-ART-HighHeap-delta.zip', 'metrics.tar.gz', 'export.sha256'):
    files.download(str(folder / name))
```

O ZIP tem os cinco nomes que `art-high-heap-apex.py` lê. As métricas ficam fora dele, em `metrics.tar.gz`. No Mac, compare o payload com a APEX `b86ebeae…`. Sem `libartd.so` no payload auditado, a expectativa é que, entre os 87 arquivos, só `lib64/libart.so` mude. A assinatura do contêiner e a árvore AVB também mudam. Qualquer outra diferença precisa de explicação antes da admissão. A admissão atualiza o hash da APEX e o sítio x18 em `art-high-heap-apex.py`, o inventário x18 de `library.rs`, a geometria em `art-images.tsv` e o mapa de `art_sweep.py`.
