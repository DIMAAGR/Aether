# Custo por chamada · Binder e visibilidade de aplicativos

Na árvore `1ea33c51`, as duas linhas de `call-repeat` de `target/call-inventory-local.tsv` agrupam grafias iguais. A inspeção e dois controles novos mostraram **zero leituras redundantes demonstradas sobre um mesmo receptor estável**. Foram preservados os dois arquivos do produto. Os ensaios caracterizam o comportamento de abertura. Sem alteração de comportamento proposta, não há ciclo Red/Green de produto a contabilizar.

## Descritores · src/subsystems/android/binder/parcel.rs

`read_parcel` 1080 lê cabeçalho, limites, offsets e payload, define limpeza por flag e seleciona um único ramo. A contagem textual de quatro chamadas a `file.metadata()` inclui três a `file_type()` e duas a `is_socket()`. Essas expressões encadeadas operam sobre metadados em memória e não correspondem a consultas adicionais ao host.

| Local | Unidade efetivamente examinada | Medição focal |
| --- | --- | --- |
| 1155, tag 5 | Um canal de entrada. Tipo socket antes da verificação de offset. | 1 |
| 1163, tags 12 e 14 | Um documento regular. Somente 14 marca a escrita exclusiva convidada. | 1 por envelope |
| 1181, tag 16 | Um arquivo compartilhado ou FIFO. O tipo é lido uma vez e usado nos dois predicados. | 1 com arquivo regular |
| 1191, tag 17 | Um canal de ponte em outra alternativa do mesmo match. O nome local é `socket`. | 1 |
| 1206, tag 3 | `check_tube` 263 valida os dois objetos. Cada chamada à closure recebe outro descritor. O primeiro fica vivo durante a validação do segundo. | 2 números distintos. Um arquivo regular na segunda posição reprova o par com 2 consultas |

`file_offset` 370 verifica alinhamento, ordem, limites e tipo. Adiantá-lo antes da recepção mudaria a ordem de consumo do fluxo e a precedência das recusas. A tag 3 verifica a forma do tubo antes de receber os dois sockets. O controle de segundo descritor errado protege contra o reuso da classificação do primeiro. A verificação do crédito em 1145 e as de memória compartilhada são objetos separados, fora da medição.

`platforms/macos/unix_rights.rs` 99–116 recebe o marcador. Com dois descritores, `platforms/macos/in_transit.rs` 29–36 classifica o socket por duplicata temporária e o recibo como FIFO. A retirada do recibo sinaliza ao remetente a chegada do socket. Com um par desse formato na tag 5 observaram-se duas consultas em trânsito e uma no consumidor. A classificação do socket reaparece através de uma fronteira de efeito. A API também aceita um único descritor, sem classificação de trânsito. Eliminar a validação do ramo perderia a verificação desse caso. Um eventual transporte tipado exigiria preservar a ordem de encerramento do recibo e avaliar os demais consumidores. A fixture usou um pipe de recibo, sem iniciar o supervisor de retenção.

## Autoridade · src/subsystems/android/activity/authority/neighbors/identity.rs

`authority.rs` 2265 chama `find_packages` 64 antes da resposta de PackageManager. Sem os dois serviços a consulta retorna cedo. `package/authority/others.rs` 53–103 produz os assuntos. A consulta de lista retorna apenas `All`, a de assinaturas recebe dois nomes ou dois UIDs, os demais pedidos relevantes retornam um ou nenhum. `unknown` 107–123 filtra os assuntos antes de qualquer admissão. A linha 74 percorre o resultado de `visible_packages` e executa `continue`. A linha 95 só atende aos demais assuntos, após nome, UID ou autoridade produzir um nome.

| Assuntos fornecidos à fixture | Chamadas a installed | Estado admitido |
| --- | ---: | --- |
| Nenhum | 0 | Vazio |
| All com a, b | 2 | a depois b |
| Name(a), Name(b) | 2 | a depois b |
| Name(a), Name(a) | 2 | A segunda versão substitui a primeira |
| Mesmo nome, primeira resposta ausente ou interrompida | 2 em cada controle | A segunda resposta é admitida em ambos |
| Mesmo UID duas vezes | 2 | Última versão |
| Authority(x) | 1 | x |

`core/app/activity/visual/neighbors.rs` 1027–1066 usa um BTreeSet de candidatos para a lista real. `package` 1208 consulta o mapa da sessão, `provider` 903 resolve a autoridade e as condições de oferta. `installed` 959 recebe acesso mutável e passa por `visible` 791, estado registrado, bibliotecas, permissões e origem da instalação. A seleção de candidatos visíveis e a autorização de ler o pacote são fronteiras diferentes. `PackageAuthority::admit` 125 substitui o estado de um nome já presente. Uma deduplicação geral descartaria a segunda observação ou a recuperação de uma ausência ou erro. A fixture demonstra esse efeito com um produtor mutável, sem atribuir frequência ao caso real. A dupla comparação de assinatura em `others.rs` 359 e seguintes não foi alterada. A redução de consultas exigiria um contrato de instantâneo comum, inclusive para erros e mudança de visibilidade.

## Provas focais reprodutíveis

macOS 27.0 (26A428), arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6. Dois executáveis separados, um caso exato por invocação. Não houve Cargo, validação global ou teste legado. O primeiro ensaio compilou a leitura real de Parcel, o envio e recebimento de SCM_RIGHTS e as verificações de trânsito. Ramos de gráficos e memória compartilhada estão marcados como inalcançáveis no harness. O segundo extrai `unknown`, `everyone`, `admit` e `find_packages` com assuntos já decodificados e serviços externos simulados. Não é execução de um convidado Android.

- `run-20261228-171236.n1LYbdev` falhou na compilação da fixture ao tentar converter UnixStream em File. A conversão por OwnedFd corrigiu o harness. `run-20261228-171242.adFscR8R` passou com código 0, um caso e oito envelopes.
- `run-20261228-171312.80QhY84E` falhou na compilação por visibilidade relativa à raiz da fixture. A adaptação de visibilidade só no harness permitiu a execução em `run-20261228-171319.XwJQFdyS`, código 0, um caso e oito entradas. O aviso de interrupção em stderr corresponde ao erro injetado. As falhas de compilação não contam como resultados funcionais.

Na raiz da árvore, com a dependência libc de debug já compilada, reproduzir cada caso em separado.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B - parcel::one_check_per_received_descriptor <<'PY'
from pathlib import Path
import subprocess, sys, tempfile
p=Path("src/subsystems/android/binder/parcel.rs").read_text()
u=Path("src/platforms/macos/unix_rights.rs").read_text()
t=Path("src/platforms/macos/in_transit.rs").read_text()
q=Path("src/subsystems/android/activity/authority/neighbors/identity.rs").read_text()
o=Path("src/subsystems/android/package/authority/others.rs").read_text()
def part(text,a,b):
    i=text.index(a)
    return text[i:text.index(b,i)]
def fn(text,name):
    return part(text,"pub(crate) fn "+name+"(","\n}")+"\n}\n"
source='''
use std::{fs::File,sync::{Mutex,Arc},io::{self,Read,Write},os::{fd::{AsFd,AsRawFd},unix::net::UnixStream}};
static STATS: Mutex<Vec<i32>>=Mutex::new(Vec::new());
static RECEIPT: Mutex<Vec<i32>>=Mutex::new(Vec::new());
trait Observed {
 fn observed(&self)->io::Result<std::fs::Metadata>;
 fn checked(&self)->io::Result<std::fs::Metadata>;
}
impl Observed for File {
 fn observed(&self)->io::Result<std::fs::Metadata>{STATS.lock().unwrap().push(self.as_raw_fd());self.metadata()}
 fn checked(&self)->io::Result<std::fs::Metadata>{RECEIPT.lock().unwrap().push(self.as_raw_fd());self.metadata()}
}
mod android {pub mod graphics_allocator {pub fn valid_buffer_size(_:u64)->bool{unreachable!()}}}
mod platforms {pub mod memory {pub mod file {
 pub fn writable_shm(_: &std::fs::File,_:u64)->std::io::Result<bool>{unreachable!()}
 pub fn readonly_shm(_: &std::fs::File,_:u64)->std::io::Result<bool>{unreachable!()}
}}}
mod in_transit {
 use super::{Observed,File,io};
 use std::{os::unix::fs::FileTypeExt,os::fd::BorrowedFd};
''' + part(t,"pub(super) fn is_socket(","fn keeper(").replace(".metadata()",".checked()") + '''
}
mod unix_rights {
 use super::in_transit;
''' + part(u,"use std::{","use super::") + part(u,"pub(crate) const LIMIT:","/// How long") + fn(u,"close_on_exec")+fn(u,"read_only_regular") + part(u,"pub(crate) fn receive_marked_file(","#[cfg(test)]") + '''
}
mod parcel {
 use super::*;
 struct BufferReference;
''' + "\n".join(l for l in p.splitlines() if any(("const "+k+":") in l for k in ("MAX_PARCEL","MAX_OFFSETS","TYPE_FD","OBJECT_SIZE","TYPE_HANDLE","TYPE_BINDER"))) + "\n" + part(p,"pub(crate) const CLEAR_BUF:","pub(super) struct Object") + part(p,"impl Parcel {\n    pub(crate) fn new(","    pub(super) fn pin_target") + part(p,"    pub(crate) fn file_offset(","    pub(super) fn transfer(") + "\n}\n" + part(p,"pub(super) fn read_payload(","pub(super) fn write_parcel(").replace(".metadata()",".observed()") + '''
 fn measure(tag:u8,accept:bool, receipt:bool)->io::Result<()> {
    let (mut tx,rx)=UnixStream::pair()?;
    let (a,b)=UnixStream::pair()?;
    let regular=File::open("src/subsystems/android/binder/parcel.rs")?;
    let mut objects=vec![0;24];
    objects[..4].copy_from_slice(&TYPE_FD.to_le_bytes());
    let offsets=if tag==3 {
        let tube=Parcel::bit_tube([a.as_fd().try_clone_to_owned()?.into(),b.as_fd().try_clone_to_owned()?.into()]);
        objects=tube.bytes.clone();tube.offsets.clone()
    } else { vec![0] };
    tx.write_all(&[offsets.len() as u8,tag])?;
    for n in offsets {tx.write_all(&n.to_le_bytes())?;}
    write_payload(&tx,&objects)?;
    let (reader,_writer)=io::pipe()?;
    let socket=matches!(tag,3|5|17);
    let first=if socket {a.as_fd()} else {regular.as_fd()};
    let mut desc=vec![first];
    if receipt{desc.push(reader.as_fd());}
    assert_eq!(unix_rights::send(tx.as_fd(), &[1],&desc)?,1);
    if tag==3 {
        let second=if accept{b.as_fd()}else{regular.as_fd()};
        assert_eq!(unix_rights::send(tx.as_fd(),&[1],&[second])?,1);
    }
    drop(tx);
    let result=read_parcel(&rx,CLEAR_BUF);
    let stats=std::mem::take(&mut *STATS.lock().unwrap());
    let extra=std::mem::take(&mut *RECEIPT.lock().unwrap());
    println!("tag={tag} accepted={} checks={} transit={}",result.is_ok(),stats.len(),extra.len());
    assert_eq!(stats.len(),if tag==3{2}else{1});
    assert_eq!(extra.len(),if receipt{2}else{0});
    if tag==3 {assert_ne!(stats[0],stats[1]);}
    if !accept {assert_eq!(result.err().unwrap().kind(),io::ErrorKind::InvalidData);return Ok(());}
    let parcel=result?;
    assert!(parcel.clear);
    assert_eq!(parcel.tube.is_some(),tag==3);
    assert_eq!(parcel.document,matches!(tag,12|14));
    assert_eq!(parcel.write_only,tag==14);
    assert_eq!(parcel.input_channel,tag==5);
    assert_eq!(parcel.shared,tag==16);
    assert_eq!(parcel.bridge,tag==17);
    Ok(())
 }
 #[test]
 fn one_check_per_received_descriptor()->io::Result<()> {
    for tag in [5,12,14,16,17,3] {measure(tag,true,false)?;}
    measure(3,false,false)?;
    measure(5,true,true)
 }
}
'''
libc,=Path("target/debug/build/libc").glob("*/out/liblibc-*.rlib")
with tempfile.TemporaryDirectory() as work:
    exe=str(Path(work)/"count")
    rc=subprocess.run(["rustc","--test","--edition=2024","--extern",f"libc={libc}","-o",exe,"-"],input=source,text=True).returncode
    if rc:sys.exit(rc)
    sys.exit(subprocess.run([exe,sys.argv[1],"--exact","--nocapture"]).returncode)
PY
```

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B - distinct_subjects_and_effects <<'PY'
from pathlib import Path
import subprocess, sys, tempfile
p=Path("src/subsystems/android/binder/parcel.rs").read_text()
u=Path("src/platforms/macos/unix_rights.rs").read_text()
t=Path("src/platforms/macos/in_transit.rs").read_text()
q=Path("src/subsystems/android/activity/authority/neighbors/identity.rs").read_text()
o=Path("src/subsystems/android/package/authority/others.rs").read_text()
def part(text,a,b):
    i=text.index(a)
    return text[i:text.index(b,i)]
def fn(text,name):
    return part(text,"pub(crate) fn "+name+"(","\n}")+"\n}\n"
source = '''
use std::io;
#[derive(Clone)]
''' + part(o,"#[derive(Debug, PartialEq, Eq)]\npub(crate) enum Subject", "/// The package a question names") + '''
struct Call<'a>(&'a [Subject]);
fn named(call:&Call<'_>)->io::Result<Vec<Subject>>{Ok(call.0.to_vec())}
const PLATFORM:&str="android";
const SYSTEM_PACKAGE_NAMES:&[&str]=&[];
struct Manifest{package:String}
struct State{app_id:i32}
struct Installed{manifest:Manifest,state:State}
struct Other{installed:Installed,version:u8}
mod app_info{
  pub fn provider_class(_: &super::Manifest,_:&str)->std::io::Result<Option<()>>{Ok(None)}
}
#[derive(Default)]
struct PackageAuthority{packages:Vec<Installed>,others:Vec<Other>}
impl PackageAuthority {
''' + part(o,"    pub(crate) fn unknown(","    /// `IPackageManager.getInstalledPackages") + part(o,"    pub(super) fn everyone(","    pub(super) fn other(") + '''
}
struct Provider{package:String}
#[derive(Default)]
struct Source { log:Vec<String>, mode:u8 }
impl Source {
 fn visible_packages(&mut self)->io::Result<Vec<String>> {Ok(vec!["a".into(),"b".into()])}
 fn package(&self,uid:u32)->Option<String>{Some(format!("uid{uid}"))}
 fn provider(&mut self,name:&str,_:&dyn Fn(&str)->bool)->io::Result<Option<Provider>> {
   Ok(Some(Provider{package:name.into()}))
 }
 fn installed(&mut self,name:&str)->io::Result<Option<Other>>{
   self.log.push(name.into());
   let version=self.log.len() as u8;
   if version==1 && self.mode==1{return Ok(None)}
   if version==1 && self.mode==2{return Err(io::ErrorKind::Interrupted.into())}
   Ok(Some(Other{installed:Installed{manifest:Manifest{package:name.into()},state:State{app_id:10004}},version}))
 }
}
struct Start {packages:Option<PackageAuthority>,others:Option<Source>}
struct Authority {start:Start}
impl Authority {
''' + part(q,"    pub(in super::super) fn find_packages(","    /// `AppOpsService.checkPackage").replace("pub(in super::super) ","") + '''
}
#[test]
fn distinct_subjects_and_effects(){
 use Subject::*;
 let ask=|subjects:&[Subject],mode:u8,expected:&[&str]|{
    let mut world=crate::Authority{start:Start{
        packages:Some(PackageAuthority::default()),
        others:Some(Source{mode,..Source::default()})}};
    world.find_packages(&Call(subjects));
    let source=world.start.others.unwrap();
    let state=world.start.packages.unwrap();
    let values:Vec<_>=state.others.iter().map(|item|item.version).collect();
    println!("{subjects:?} mode={mode} calls={:?} retained={values:?}",source.log);
    assert_eq!(source.log,expected);
    assert_eq!(values.last().copied().unwrap_or(0) as usize,expected.len());
 };
 ask(&[],0,&[]);
 ask(&[All],0,&["a","b"]);
 ask(&[Name("a".into()),Name("b".into())],0,&["a","b"]);
 for mode in [0,1,2]{ask(&[Name("a".into()),Name("a".into())],mode,&["a","a"]);}
 ask(&[Uid(10004),Uid(10004)],0,&["uid10004","uid10004"]);
 ask(&[Authority("x".into())],0,&["x"]);
}
'''
source=source.replace("pub(super) fn everyone","fn everyone")
with tempfile.TemporaryDirectory() as work:
    exe=str(Path(work)/"count")
    rc=subprocess.run(["rustc","--test","--edition=2024","-o",exe,"-"],input=source,text=True).returncode
    if rc:sys.exit(rc)
    sys.exit(subprocess.run([exe,sys.argv[1],"--exact","--nocapture"]).returncode)
PY
```
