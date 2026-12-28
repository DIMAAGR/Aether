# AET-247 · Custo das reservas por método

Em `1ea33c51`, a inspeção de `src/core/app/activity/visual/container/transaction.rs` identificou a repetição de `metadata()` no descritor já retido. R247-S5 confirmou a diferença com diretórios, locks e notas reais de um diretório privado no macOS 27.0 (26A428), arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6, libc já compilada em `liblibc-355b5906a35eb1fc.rlib`.

## Medição

O caso exato `container::transaction::reconstrucao_custo::reads_named_identity_at_each_effect_once` foi injetado apenas no executável temporário. Cada etapa executou um teste e filtrou os quatro de [posse](tdd_staging.md). Red em `run-20261228-170639.6OzY9iQh`, código 101 ao comparar os pares observados com os limites de quatro e cinco. Green em `run-20261228-170657.RXKP5b9a`, código 0, guardando a identidade original. Refactor em `run-20261228-170715.RO6tpckc`, código 0, vinculando a reserva por empréstimo ao mesmo `Held`. Os avisos de itens sem uso são do recorte isolado.

Cada linha é uma operação do harness, sem medir a preparação ou a verificação dos APKs. As três colunas da direita são idênticas nas três execuções.

| Operação | metadata antes | metadata depois | read_note | entries | open_directory |
| --- | ---: | ---: | ---: | ---: | ---: |
| Publicar após callback vazio | 6 | 4 | 2 | 1 | 3 |
| Ocultar o diretório publicado | 8 | 5 | 1 | 0 | 3 |
| Recuperar um único candidato ainda bloqueado | 0 | 0 | 0 | 1 | 1 |
| Recuperar o mesmo candidato após queda do lock, só com nota | 2 | 2 | 1 | 2 | 4 |
| Recuperar candidato alheio, sem nota | 2 | 2 | 1 | 1 | 1 |
| Desfazer falha de espaço no callback, só com nota | 4 | 4 | 1 | 2 | 4 |

O primeiro contador cobre as chamadas diretas de `metadata` em `transaction.rs`. Os outros contam entradas nas funções de `private_files.rs`, incluindo as chamadas de `remove_tree`. Por exemplo, ao retirar uma árvore que contém só a nota, há a abertura inicial e três aberturas para conferir o nome antes de percorrer, antes do único filho e antes da retirada final. Consultas de metadados internas dessas primitivas ficam fora da primeira coluna. A medição é de chamadas Rust, sem extrapolar para tempo, syscalls ou bytes de uma instalação completa.

## Decisões por método

As linhas são da versão após o refino. A fachada em `container.rs` chama a recuperação nas entradas de instalação e remoção (573 e 689). O ramo de primeira instalação chama `install` (623). A remoção chama `hide` (701) e `discard` (708), separados pela sincronização do pai, notificação e retirada do índice.

| Método | Chamadas e decisão |
| --- | --- |
| `denied` 10 | Converte o motivo comum em erro sem consultar o disco. Só participa das recusas. |
| `Reservation::for_directory` 35 | Lê pai e diretório uma vez cada. `dev`, `uid` e `ino` acessam os valores em memória. Formata nome e valor da nota uma vez por reserva. Retém a imagem de metadados no escopo da operação e empresta o descritor sob lock. O custo em memória é um `Metadata` e uma referência, sem cache global ou duplicação de fd. |
| `same` 27 | Cada comparação abre o nome naquele momento, lê sua identidade atual e compara tipo, dispositivo, inode e UID com os dados adquiridos. Foi retirada uma consulta ao descritor retido por comparação. A referência original também evita aceitar uma mudança de UID apenas porque as duas leituras posteriores coincidem. |
| `create` 57 | Grava uma nota exclusiva com `create_note` no descritor emprestado. Não repete a obtenção de identidade. A presença da nota é necessária à recuperação após interrupção. |
| `matches` 61 | Uma leitura por decisão. Ausência, formato impróprio e conteúdo divergente preservam a pasta. Outros erros sobem ao chamador. |
| `require` 76 | Converte a resposta negativa de `matches` em recusa. A recuperação usa diretamente a resposta booleana para ignorar uma pasta sem posse. Não há segunda leitura dentro de uma decisão. |
| `move_exclusive` 83 | Exige a nota da reserva, confere o nome de origem e só então faz o rename sem substituir. O callback de instalação e a gravação da nota na retirada invalidam qualquer comparação de nome anterior. |
| `release` 97 | Relê a nota antes de a remover. Tanto o sucesso do rename de publicação quanto uma falha de ocultação separam a leitura de autorização da retirada da nota. O resultado anterior não autoriza esse novo efeito. |
| `install` 105 | Cria e abre a pasta, adquire o lock e enumera o filho uma vez para recusar conteúdo encontrado entre criação e abertura. Essa leitura tem objeto diferente da enumeração do pai em recuperação. Após o callback verifica a origem e, após a publicação, o destino. Duas consultas ao descritor retido foram evitadas. Uma falha de preparo ou rename passa a `discard`. |
| `hide` 132 | Verifica o nome antes de gravar a nota no aplicativo, novamente antes de renomear e, no novo nome, depois do rename. As três consultas repetidas ao descritor retido foram evitadas. Uma tentativa bloqueada libera só a nota comprovada. |
| `discard` 150 | Reconstitui a reserva e relê a nota para um efeito destrutivo posterior. O callback ou o trabalho de remoção do índice pode ter revogado a reserva. `remove_tree` reconfirma o vínculo do nome durante a travessia. |
| `recover` 157 | Uma enumeração do pai por chamada. Formato de nome e tipo filtram antes de abrir e tentar lock. Uma reserva ativa evita leituras de nota e de identidade. Cada candidato desbloqueado tem decisão própria. Agregar o UID do pai por toda a varredura estenderia uma observação sobre outras retiradas. A enumeração interna na exclusão visita outro diretório. |

Os auxiliares de teste `fixture` e `foreign` e os quatro casos de posse permanecem sem mudanças. Sua criação de ambientes, leitura de sentinelas e chamadas de recuperação exercitam fronteiras distintas e estão fora do custo de produção.

## Salvaguardas e reprodução

Não há cache de autorização, redução de conferências de nomes ou reuso de uma leitura de nota em duas mutações. O lock mantém o descritor vivo no escopo da reserva. Continuam os limites de escrita por outro processo do mesmo usuário e a janela entre comparação e rename descritos em [TDD de staging](tdd_staging.md). A prova isolada não executa CLI, Settings, bateria, assinatura ou instalação completa.

Na raiz da árvore, o script copia trechos para stdin do compilador. O contador de metadados encaminha a chamada ao mesmo `File::metadata`. Os demais contadores são inseridos na entrada das funções nativas sem substituir sua implementação. A instrumentação não integra o runtime.

```sh
nome=reads_named_identity_at_each_effect_once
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
instrument = """
mod calls {
    use std::{fs::{File,Metadata},io,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
    static COUNTS: [AtomicUsize;4] = [const {AtomicUsize::new(0)}; 4];
    pub fn add(index:usize){COUNTS[index].fetch_add(1,Relaxed);}
    pub fn take()->[usize;4]{std::array::from_fn(|i| COUNTS[i].swap(0,Relaxed))}
    pub trait Observe {fn measured_metadata(&self)->io::Result<Metadata>;}
    impl Observe for File {
        fn measured_metadata(&self)->io::Result<Metadata>{
            add(0);
            self.metadata()
        }
    }
}
"""
for index, name in enumerate(("read_note", "entries", "open_directory"),1):
    header = "pub(crate) fn " + name + "("
    assert files.count(header) == 1
    at = files.index("{",files.index(header)) + 1
    files = files[:at] + f"crate::calls::add({index});" + files[at:]
tx = tx.replace("use super::{Held,", "use crate::calls::Observe;\nuse super::{Held,",1)
tx = tx.replace(".metadata()?",".measured_metadata()?")
tx += '''
#[cfg(test)]
mod reconstrucao_custo {
    use super::*;
    use crate::calls::take;
    #[test]
    fn reads_named_identity_at_each_effect_once() -> io::Result<()> {
        let root=std::env::temp_dir().join("private");
        std::fs::create_dir(&root)?;
        let parent=File::open(&root)?;
        let stage=".install-11111111111111111111111111111111";
        let gone=".remove-22222222222222222222222222222222";
        take();
        let held=install(&parent,stage,"test.aet", |_|Ok(()))?;
        let publish=take();
        hide(&parent,b"test.aet",&parent,gone,&held)?;
        let hide=take();
        recover(&parent)?;
        let active=take();
        assert!(root.join(gone).is_dir());
        drop(held);
        recover(&parent)?;
        let abandoned=take();
        assert!(!root.join(gone).exists());
        std::fs::create_dir(root.join(stage))?;
        recover(&parent)?;
        let foreign=take();
        assert!(root.join(stage).is_dir());
        std::fs::remove_dir(root.join(stage))?;
        let failure=install(&parent,stage,"test.aet", |_|Err(ErrorKind::StorageFull.into()));
        assert_eq!(failure.unwrap_err().kind(),ErrorKind::StorageFull);
        let rollback=take();
        assert!(!root.join(stage).exists());
        println!("publish {publish:?} hide {hide:?} active {active:?} abandoned {abandoned:?} foreign {foreign:?} rollback {rollback:?}");
        assert_eq!((publish,hide),([4,2,1,3],[5,1,0,3]));
        Ok(())
    }
}
'''
source = instrument + (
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
    sys.exit(subprocess.run([exe, "container::transaction::reconstrucao_custo::"+sys.argv[1],"--exact","--nocapture"],env={"TMPDIR":work}).returncode)
PY
```

Integração do produto com keystore e telemetry em 28/12. Um nome exato por execução do libtest emitido em 171823.58vB7iDM. Cada caso teve um aprovado e 1.520 filtrados. R247-S1 171937.jWXfvtF9, S2 171937.VHmyXSMs, S3 171937.H2AQEkcI e S4 171937.176hpDk9. A execução que produziu o binário teve a falha esperada de R247-TMP, registrada separadamente.
