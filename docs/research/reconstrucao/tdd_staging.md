# AET-247 · Posse do staging na instalação e remoção de um container

Recorte O03 em `b9d3aa9d`. Ambiente macOS 27.0 (26A428) arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6 e o artefato existente `liblibc-355b5906a35eb1fc.rlib`. O harness compila só o recorte de produção com rustc e seleciona um nome exato em pasta temporária privada. As únicas entradas de filesystem são da fixture. Os descritores, notas, locks, renames e remoções usam as primitivas reais do macOS.

## Resultados

Logs locais do coletor com prefixo `run-20261228-`. O executável selecionou um teste e filtrou três em cada chamada. Todos os Reds falharam em asserções com código 101. Todas as chamadas Green e Refactor terminaram com código 0. Os avisos sobre itens sem uso no harness decorrem da compilação parcial.

| Caso | Sufixo de `container::transaction::reconstrucao_staging::` | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| R247-S1 | `foreign_reservations_survive_before_acquisition` | 170101.Kv05PH50 | 170212.YYn4Usfu | 170246.0Pdv5Nyz |
| R247-S2 | `exchange_after_check_never_publishes_a_replacement` | 170108.61XTAEa9 | 170213.M0BSjSnR | 170247.IJSCPWis |
| R247-S3 | `removal_rechecks_source_and_recovers_only_its_reservation` | 170108.A9bgqumj | 170213.mCd1qoP5 | 170247.7nHh7WeL |
| R247-S4 | `lost_reservation_prevents_rollback` | 170109.RUirVkWa | 170214.Rjucg9DU | 170248.VR0RM9w3 |

- S1 prepara `.install-` e `.remove-` com nonce válido e sentinela. Antes, a recuperação coletava ambas e a tentativa chegava a `StorageFull`. Agora falha na criação com `AlreadyExists`, sem publicação e com os dois conteúdos intactos.
- S2 troca o diretório no último ponto de intervenção de `Step::Checked`. Antes, o rename do substituto retornava sucesso. Agora há `PermissionDenied`. A pasta original e a sentinela alheia permanecem fora da pasta publicada.
- S3 escreve arquivos sintéticos `base.apk` e `split.apk`, confere a retirada da nota de instalação e troca o nome de origem antes de ocultar. Antes, a retirada do substituto retornava sucesso. Agora é recusada. A retirada legítima deixa a pasta protegida enquanto o lock está ativo e a próxima recuperação a coleta depois de soltar o lock.
- S4 retira o registro antes de simular falta de espaço. Antes, a limpeza removia a pasta e devolvia `StorageFull`. Agora a ausência da prova impede a remoção com `PermissionDenied`. Nova recuperação conserva a sentinela.

## Decisão e limites

`visual/container.rs` mantém a seleção, a conferência dos APKs, o recibo, as etapas e a atualização de índice. `visual/container/transaction.rs` reserva o nome, exige pasta vazia na aquisição inicial, usa `Held::exclusive` e grava uma nota privada no diretório aberto. O valor inclui versão, dispositivo, inode do pai, inode do diretório, UID e nome com nonce. A reserva de remoção é emitida antes de ocultar o diretório e viaja com ele. A nota usa `create_note` e `read_note` por descritor, sem seguir o link, criar nova FFI ou depender de suporte a xattrs. Nenhum arquivo lateral aparece no diretório pai.

O refino reúne a reconfirmação de origem e o rename exclusivo em `move_exclusive` e reutiliza `discard` para desfazer uma tentativa. A publicação só começa após a conferência de base e splits e o retorno de `Step::Checked`. Há conferência do destino após o rename. Erro posterior ao commit não autoriza desfazer pelo nome antigo. Em CLI, Finder e Settings a política se aplica ao mesmo Core sem opção administrativa nova. O staging de revisão da interface Swift e o da sessão Binder são fronteiras distintas.

O custo adicional inclui uma enumeração da pasta nova, criação, leituras e retirada de uma nota e consultas de identidade. A recuperação considera nomes de operação e tenta lock não bloqueante. O registro não exige reler APKs nem calcular digests. Não houve medição de latência nem contagem de bytes de instalação real.

Uma pasta legada sem nota, uma aquisição interrompida antes do registro ou uma limpeza interrompida depois de perder a nota ficam para inspeção. Um nome plausível e a ausência de lock não bastam. Os casos congelados de morte após `Reserved` e após `hidden` continuam exigindo coleta no próximo uso. A nova reserva precede esses dois pontos e os testes antigos não foram modificados nem executados. A reversão deve preservar pastas incertas e o último recibo confirmado. Evitar reaplicar uma recuperação baseada só no nome.

A nota identifica a transação no domínio privado do usuário. Um processo nativo com o mesmo acesso de escrita pode fabricar uma nota. A comparação por descritor e o rename exclusivo são chamadas distintas. Não constituem um compare-and-swap do inode de origem. A prova cobre a troca determinística no callback e não elimina toda corrida de um escritor externo entre chamadas. A fixture não valida assinatura, autorização, conteúdo de APK, atualização em outra geração, boot Android nem o fluxo Finder. Esses critérios continuam pendentes para a validação do lote.

## Reprodução

Executar na raiz do checkout. Informar apenas um sufixo da tabela. O Red foi rodado com os testes novos presentes e a fachada ainda original. Nesse estado o script extrai a aquisição, a conferência, o rename e o rollback originais. Substitui o callback de `Checked` pela intervenção da fixture sem incluir a preparação de APK. Após o corte usa o módulo novo diretamente. A opção `--cfg` habilita as primitivas reais de staging. O harness usa o artefato libc já construído e não executa Cargo.

```sh
nome=foreign_reservations_survive_before_acquisition
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B - "$nome" <<'PY'
from pathlib import Path
import subprocess, sys, tempfile
base = Path("src/platforms/macos")
native = (base/"private_files.rs").read_text()
locks = (base/"memory/file.rs").read_text()
container = Path("src/core/app/activity/visual/container.rs")
app = container.read_text()
tx = container.with_suffix("").joinpath("transaction.rs").read_text()
def take(text, start, end):
    i = text.index(start)
    return text[i:text.index(end,i)]
def fn(text, name):
    return take(text,name,"\n}") + "\n}\n"
files = (
    take(native,"use std::{","pub(crate) fn same_version")
    + fn(native,"fn component(")
    + take(native,"pub(crate) fn remove(","impl Entry")
    + take(native,"fn directory_at(","/// A name inside a directory as the volume")
)
flock = "use std::{io,os::fd::{AsRawFd,BorrowedFd}};\n" + "".join(
    fn(locks,"pub(crate) fn "+n+"(") for n in ("lock_exclusive","lock_shared","unlock"))
if "mod transaction;" not in app:
    # Red. O callback representa a última intervenção em Step::Checked.
    tx = ("""use super::{files,Held};
use std::{fs::File,io::{self,ErrorKind}};
fn install(parent:&File,stage:&str,name:&str,prepare:impl FnOnce(&File)->io::Result<()>) -> io::Result<Held> {
""" + take(app,"    files::make_directory(parent, stage.as_bytes())?;","        step(Step::Reserved)?;")
    + take(app,"        let current = files::open_directory(parent, stage.as_bytes())?;","    remember(parent, name, &pinned.0)?;")
      .replace("step(Step::Checked)?;","prepare(&pinned.0)?;").replace("folder(name).as_bytes()","name.as_bytes()")
    + """Ok(pinned) }
fn hide(holder:&File,leaf:&[u8],parent:&File,gone:&str,_dir:&Held)->io::Result<()> {
""" + take(app,"    files::rename(\n        &holder,", "    parent.sync_all()?;").replace("leaf.as_encoded_bytes()","leaf")
    + "Ok(()) }\n" + tx)
source = (
    "mod platforms {pub mod memory {pub mod file {\n"+flock+"}}\npub mod private_files {\n"+files+"}}\n"
    + "mod container { use crate::platforms::private_files as files; use files::Held; use std::{fs::File,io};\n"
    + take(app,"const INSTALLING:", "pub(super) fn home(")
    + fn(app,"pub(super) fn recover(")
    + "mod transaction {\n" + tx + "\n}}\n"
)
libc, = Path("target/debug/build/libc").glob("*/out/liblibc-*.rlib")
with tempfile.TemporaryDirectory() as work:
    exe = str(Path(work)/"staging")
    rc = subprocess.run(["rustc","--edition=2024","--test","--cfg",'feature="keystore"', "--extern",f"libc={libc}", "-o",exe,"-"], input=source,text=True).returncode
    if rc: sys.exit(rc)
    sys.exit(subprocess.run([exe, "container::transaction::reconstrucao_staging::"+sys.argv[1],"--exact","--nocapture"],env={"TMPDIR":work}).returncode)
PY
```

R247-S1 a S4 passaram também no binário de biblioteca de 170431.T7DC2KMO, keystore e telemetry, nomes dos cases.tsv com --exact e --nocapture. Sufixos 170501.716bHfd1, 170501.HMubnJsp, 170501.V7Dnc0KS e 170501.BUXCSBXn respectivamente, um aprovado e 1.519 filtrados por execução.
