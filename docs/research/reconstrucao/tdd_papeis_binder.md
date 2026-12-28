# AET-249 · Participantes iniciais da sessão Binder

O [mapa de migração](indices/migracao.tsv) não atribui módulos de `src/subsystems/android` à AET-248. O corte AND-561 da [AET-249](../../../tasks/249-autoridades-android.md) trata a admissão do supervisor. Base de leitura `1ea33c51`, primeira prova em `c87804d3`, segunda em `c8fb427e`, conferência final em `e08a3b6c`. A alteração se limita a `src/subsystems/android/binder/context_transport.rs` e ao novo `context_transport/admission.rs`.

## Resultado e limites

macOS 27.0 (26A428) arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6. Os IDs locais usam prefixo `run-20261228-`. Cada executável recebeu um único nome exato. Os Reds funcionais saíram com 101 e as demais etapas funcionais com 0.

| Caso | Red | Green | Refino e conferência | Visitas do iterador |
| --- | --- | --- | --- | --- |
| R249-B1 | 172046.0eB6DVg9 | 172107.rf6BVPLa | 172141.BcchlVVa e 172411.Sj4NDU0P | 15 → 4 com tela ativa e 15 → 4 após revogação |
| R249-B2 | 172316.3638Ooww | 172344.gEsZPUQr | 172410.bneGYM3m | 24 → 12 no conjunto de três listas com quatro participantes |

`172309.ZT2AK9TJ` falhou ao compilar o harness B2. O delimitador de extração encontrou outra variável `apps` antes da prévia. A seleção da expressão com `ok_or` corrigiu a extração antes do Red. O aviso sobre variantes sem uso reflete o escopo limitado dos participantes da fixture.

- B1 usa ServiceManager, cliente visual, titular e Shell. O Red percorreu três vezes os quatro participantes e mais três até o índice 2 da tela. A fixture inverte cliente e titular, recusa titular duplicado, cliente ausente, duplicado ou divergente e os cinco papéis exclusivos da sessão de referência em ambas as ordens. Confere também referência sem titular, veto de lançamento gerenciado e política de propriedades, índice incorreto e revogação com `NotConnected`. A lista de propriedades é consultada uma vez na entrada válida e zero vezes nos vetos prévios.
- B2 exercita sessões de referência com um, dois ou nenhum cliente visual. O Red usou o seletor de B1 e o filtro de prévia extraído de `supervise`. Só o cliente único identifica uma prévia. Uma sessão sem prévia solicitada pode continuar com múltiplos clientes. A recusa de uma prévia sem cliente único continua no ponto onde o fluxo é consumido.

Os dois casos novos são internos ao módulo. O executável temporário usa o enum de produção, duas identidades de teste, uma publicação de janela simulada e uma concessão revogável em memória. As contagens são de visitas Rust. O ensaio não mede latência, não executa threads do broker, não prepara a tela macOS real e não confirma Binder integrado, SystemServer, transporte de Parcel ou baseline. Não foram executados Cargo nem testes anteriores.

## Métodos e efeitos

| Local | Chamadas e decisão |
| --- | --- |
| `admission.rs::classify` 15 | Um percurso de até N participantes, sem clone, vetor adicional ou ordenação. Mantém dono, último cliente e indicadores de multiplicidade e de papel reservado. Compara o índice apenas quando encontra o titular. A presença de papéis de referência só veta uma sessão com titular hospedado. |
| `validate_activity_roles` 52 | Projeção de teste da mesma classificação sem concessão. Mantém o contrato e os caminhos dos testes de papéis anteriores. |
| `hosted_visual_app` 60 | Preserva a entrada pública da crate e retorna só o titular. As validações prévias em `core/app/activity/direct_domain.rs` 295 e `subsystems/linux/mod.rs` 409 acontecem antes da preparação. O supervisor valida novamente quando pode ter ocorrido revogação. |
| `select_visual` 69 | Uma classificação por tentativa. Sem titular, retorna a classificação de referência. Com titular, exige display, modo compatível e titular da janela antes do único percurso potencial de propriedades. Só então confere a concessão viva. Nenhum resultado de autorização é retido entre tentativas. |
| `context_transport.rs::supervise` 785 | Lê a lista imutável na entrada e consome a prévia em 882 sem revarrer participantes. A primeira posição e o índice do display continuam conferidos por acesso direto para o manager e para autorização de exibição. Os testes `hosted.is_some()` apenas consultam um Option copiado. As três revogações pertencem a escopos de término diferentes. A iteração posterior que move canais, notificações e concessões para workers produz efeitos e permanece separada. |
| `ManagerChannel::{new,subscribe,serve}` 705–729 | Um emissor por observador. O callback publica antes de avisar cada assinante. O fechamento sem publicação não envia prontidão. A espera pelo compositor e a consulta posterior à disponibilidade do manager protegem instantes diferentes. |
| `serve` e `serve_endpoint` | A leitura inicial separa cancelamento de handshake truncado. Os dois sítios de `serve_endpoint` são alternativas, um com publicador e outro sem ele. A reserva de participação dura até a saída do endpoint. Leituras de canal e slot em opcodes diferentes consomem bytes distintos. Preservados o encerramento, os joins e a chegada de participantes tardios. |

A alteração não transfere autoridade, nem confere acesso extra à CLI ou ao Settings. Em reversão, restaurar em conjunto a seleção e a leitura de prévia na fachada após drenar as sessões. O restante da separação de cliente, entrega e endpoint do AND-561 segue fora deste corte.

## Reprodução

Na raiz, substituir `nome` por `context_transport::admission::reconstrucao_preview::preview_uses_the_initial_roster_without_rescanning` para o segundo caso. A ramificação de Red B1 corresponde à fachada de abertura com o primeiro teste novo no arquivo de destino. A de B2 corresponde à seleção de B1 com o segundo teste já escrito. No código final ambos compilam diretamente o arquivo de admissão.

```sh
nome=context_transport::admission::reconstrucao_papeis::one_pass_preserves_display_ownership_and_revocation
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B - "$nome" <<'PY'
from pathlib import Path
import tempfile, subprocess, sys
base=Path("src/subsystems/android/binder")
main=(base/"context_transport.rs").read_text()
leaf=(base/"context_transport/admission.rs").read_text()
policy=(base/"policy.rs").read_text()
roles=policy[policy.index("#[derive(Clone, Copy)]"):policy.index("impl PeerIdentity")]
if "mod admission;" not in main:
    leaf="use super::FixturePrincipal;\nuse std::io;\n"+main[main.index("fn validate_activity_roles("):main.index("#[test]\nfn the_activity_endpoint_")]+leaf
if "fn select_visual(" not in leaf:
    old = main[main.index("let mut apps = participants.iter().filter_map"):main.index("let app = apps.next().ok_or")]
    # Only preview outcomes are observed. None means denial if preview was requested.
    leaf += """
    struct Selected{ hosted:Option<AdmittedApp>, preview:Option<AdmittedApp> }
    fn select_visual(
        roles: impl Iterator<Item=FixturePrincipal> + Clone,
        properties:impl Iterator<Item=FixturePrincipal>,
        display: Option<&(usize,crate::display::PrivateDisplay)>,
        managed:bool
    )->io::Result<Selected> {
        let hosted=hosted_visual_app(roles.clone(),properties,display,managed)?;
    """+old.replace("participants.iter().filter_map(|(_, role, _)|","roles.filter_map(|role|").replace("Some(*app)","Some(app)")+"""
        let first=apps.next();
        let preview=if first.is_some() && apps.next().is_none(){first}else{None};
        Ok(Selected{hosted,preview})
    }
    """
source = '''
mod android {
    pub mod admission {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub struct AdmittedApp(pub u8);
        impl AdmittedApp {
            pub fn all()->impl Iterator<Item=Self>{(0..2).map(Self)}
        }
    }
    pub mod visual_fixture {
        use super::admission::AdmittedApp;
        pub enum VisualFixture { Counter }
        impl VisualFixture {pub fn app(&self)->AdmittedApp{AdmittedApp(0)}}
    }
    pub mod display {
        use std::{rc::Rc,cell::Cell,io};
        pub struct DisplayConfiguration;
        impl DisplayConfiguration {
            pub fn new(_:u32,_:u32,_:u32)->io::Result<Self>{Ok(Self)}
        }
        pub struct Window { pub app:super::admission::AdmittedApp }
        pub struct PrivateDisplay {pub windows:Option<Box<Window>>, live:Rc<Cell<bool>>}
        pub fn private_display(_:DisplayConfiguration)->io::Result<PrivateDisplay>{
            Ok(PrivateDisplay{windows:None,live:Rc::new(Cell::new(true))})
        }
        pub struct Revocation(Rc<Cell<bool>>);
        impl Revocation{pub fn revoke(&self){self.0.set(false)}}
        impl PrivateDisplay{
            pub fn active(&self)->bool{self.live.get()}
            pub fn revocation(&self)->Revocation{Revocation(self.live.clone())}
        }
    }
    pub mod activity {pub mod authority {
        use crate::android::{admission::AdmittedApp,display::{PrivateDisplay,Window}};
        pub struct Start {pub bind:Bind}
        pub struct Bind {pub services:Vec<()>}
        pub fn captured_start()->Start{Start{bind:Bind{services:Vec::new()}}}
        impl Start{
            pub fn prepare_windows(&mut self,app:AdmittedApp,d:&mut PrivateDisplay,_:bool)->std::io::Result<()>{
                d.windows=Some(Box::new(Window{app}));
                Ok(())
            }
        }
    }}
}
use android::display;
mod context_transport {
''' + roles + '\nmod admission {\n' + leaf + '\n}\n}\n'
with tempfile.TemporaryDirectory() as work:
    exe=str(Path(work)/"role")
    rc=subprocess.run(["rustc","--edition=2024","--test","-o",exe,"-"],input=source,text=True).returncode
    if rc: sys.exit(rc)
    sys.exit(subprocess.run([exe,sys.argv[1],"--exact","--nocapture"]).returncode)
PY
```

## Integração de biblioteca

Em 172413.7mbSYP5B o executor interrompeu antes de Cargo por colisão entre o ID da ponte de perfil e o controle de alocações. O controle Python passou a se chamar P244-JSON, preservando P244-14 para a ponte. Em 172435.lF9gNfxO, focused.py R249-B1 com keystore,telemetry passou, quatro visitas com grant ativo e quatro após revogação. Em 172512.AQh2I6wp, mesmo binário e nome exato de R249-B2. Cada execução passou com 1.523 filtrados. A conferência de hashes e blocos legados em 172412.bAi6GqxJ saiu com código zero, sem executar os casos.
