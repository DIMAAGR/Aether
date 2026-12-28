# AET-245 · Solicitação tipada de perfil na CLI

28/12/2026 · início em `c09f370e`, árvore em `b9d3aa9d` ao fim da primeira passagem com mudanças paralelas preservadas. macOS 27.0 26A428 arm64, SDK 27.0 e rustc 1.100.1 20ddd0171. Primeira passagem restrita a [profile](../../../src/interfaces/cli/profile/mod.rs). [main.rs](../../../src/main.rs#L7) declara interfaces, que [declara cli](../../../src/interfaces/mod.rs). O alvo é o binário implícito aether de [Cargo.toml](../../../Cargo.toml). Os sete [IDs de produto](../../../tests/reconstrucao/cases.tsv) usam bin:aether com keystore,telemetry. O primeiro harness também exercita a recusa sem telemetry.

## Decisão de encaminhamento

[ProfileRequest](../../../src/interfaces/cli/profile/request.rs) representa duas rotas exclusivas. O chamador pode usar [run_profile_with](../../../src/interfaces/cli/profile/report.rs) para entregar o CoreRequest a uma única função de consumo. A saída dessa função é final inclusive em indisponibilidade, recusa ou falha. A opção run_profile sem consumidor responde HOST em stderr no caminho Core, antes de qualquer consulta a binário de laboratório, scripts ou mapa de aplicativos. A CLI não pode anunciar ativação apenas por ter aceitado a gramática.

| Entrada | Resultado pretendido do adaptador |
|---|---|
| `run vlc --profile` ou `profile vlc` | Laboratório original por compatibilidade. A seleção explícita `--profile-source lab` usa o mesmo leitor de opções e a mesma execução |
| `run com.google.android.gms --profile --profile-source core` | Solicitação agregada ao Core, sem resolver o pacote pelo catálogo Python |
| `run org.videolan.vlc --profile --profile-scope package --profile-min-duration 100us` | Core, escopo package, corte de 100.000 ns |
| `profile org.videolan.vlc memory and export as json --trace` | Mesma intenção que run com perfil de memória, trace e JSON explícitos |
| `run com.google.android.apps.docs --profile --trace` | Alvo opaco para admissão normal pelo runtime. Aceite da gramática não demonstra suporte ao aplicativo |

A seleção explícita de laboratório conflita com trace, escopo, duração mínima ou métricas, que implicam Core. Cada nova flag tem ocorrência única. A duração aceita inteiros sem sinal em ns, us, ms e s com verificação de overflow. O adaptador preserva foco canônico e ordem, remove repetição de métricas e aceita cpu, waits, alloc, stacks e gpu. Regime precisa pertencer ao vocabulário. Deep e trace são exclusivos, assim como HTML e JSON. Sem evidência, benchmark e repetição continuam incompatíveis com o perfil. O usuário do Core recebe erros sem eco de valores arbitrários. Os diagnósticos antigos da rota de laboratório permanecem no contrato legado. A interpretação de alvo, disponibilidade por build, suporte a filtros e formato, autorização, verificação de destino privado e cobrança do corte após medição pertencem ao consumidor. Recusar opções que ele não consegue cumprir.

Para integrar no [despacho externo](../../../src/interfaces/cli/mod.rs), passar a cauda do verbo profile a `profile::parse_profile_command`. Para run, chamar `profile::parse_run_command` antes de `natural::translate`. Um resultado None conserva a tradução e o caminho antigo. O método [ProfileOptions::parse_run_args](../../../src/interfaces/cli/profile/options.rs) continua recebendo argv tradicional e devolve a decisão tipada. O adaptador remove apenas as novas opções antes de solicitar a normalização natural. O parser natural comum rejeita flags desconhecidas e continuou sem alterações neste recorte. A nova superfície de consumo, explain, autocomplete, Settings e abertura real ficam com os respectivos donos.

## TDD focal

A [fixture](../../../src/interfaces/cli/profile/reconstrucao_profile_cli.rs) usa argv sintético, traduções reais e uma função de consumo que retorna REJECTED deliberadamente. O controle inicial submetia as opções ao leitor anterior que recusava a fonte explícita. O quarto caso cobre a interpolação de valores em erros que se tornou visível após o primeiro Green. Refactor concentrou a origem num enum e isolou o tratamento de diagnósticos. Os testes não executam aplicativo ou coletor. Os controles existentes incluídos no harness pela árvore de módulos foram filtrados.

Os sufixos abaixo identificam os diretórios `~/.local/share/aether-context-tools/logs/run-20261228-` com stdout.log, stderr.log e exit.txt. Cada execução selecionou um teste, zero ignorados e duração de 0,00 s na resolução exibida. Os oito ou nove restantes foram filtrados. O status de indisponibilidade e a mensagem em stderr de P245-01C são o controle exigido.

| Caso | Desvio observado e condição de aceite | Red 101 | Green 0 | Refactor 0 |
|---|---|---|---|---|
| P245-01A legacy_source_is_stable | Fonte lab explícita recusada. Deve preservar opções e mensagens de erro do legado | 170018.OmyYuv62 | 170109.4tBAZLCN | 170229.2iRYnP3m |
| P245-01B core_grammar_is_typed | Fonte core recusada. Exigir modo, unidade, formato, escopo, regime, foco, métricas e recusas por conflito ou overflow | 170021.eq6Xlr2N | 170113.4y3tDS3I | 170230.qjEMIFKs |
| P245-01C core_never_falls_back | Rota Core inexistente. Comparar formas tradicional, natural e mista, HOST sem consumidor e uma chamada exata com recusa propagada | 170024.v9cL8bZ3 | 170115.57UwDXes | 170234.cTNqFZkl |
| P245-01D core_errors_do_not_echo_inputs | Sentinela sintética apareceu no erro. Proteger diagnósticos de Core sem alterar o erro anterior da rota lab | 170151.E99Z9YHI | 170202.uoR9geqR | 170226.BLdfHpMN |

Compilações com status 0 em 170013.9VDqLQzv, 170106.xcAQIfNx, 170149.FvQ23ySt, 170201.vFlV7VEC e 170221.4UEJZmdY. Sem Cargo, legado em execução, baterias ou benchmark. A montagem isolada dispensa o restante da CLI e usa a definição real de FailureClass, com alias local para o nome da biblioteca.

## Reprodução de um caso

Montagem temporária original em `target/p245cli.DEGQzyl5`. Para montar novamente na raiz e executar apenas o ID escolhido, aqui P245-01C, usar o nome completo após o diretório de saída.

```sh
d=$(umask 077; mktemp -d target/p245cli.XXXXXXXX)
cat > "$d/harness.rs" <<EOF
#![allow(dead_code, unused_imports)]
extern crate self as aether;
#[path="$PWD/src/core/foundation/failure.rs"]
mod failure;
pub use failure::FailureClass;
mod interfaces { pub(crate) mod cli {
    #[path="$PWD/src/interfaces/cli/exit.rs"]
    mod exit;
    #[path="$PWD/src/interfaces/cli/natural/mod.rs"]
    pub(crate) mod natural;
    #[path="$PWD/src/interfaces/cli/profile/mod.rs"]
    pub(crate) mod profile;
} }
EOF
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal env CARGO_MANIFEST_DIR="$PWD" rustc --remap-path-prefix="$PWD/"= --edition 2024 --test --cfg 'feature="keystore"' "$d/harness.rs" -o "$d/harness"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal "$d/harness" interfaces::cli::profile::reconstrucao_profile_cli::core_never_falls_back --exact --nocapture
```

Em reversão, desconectar a função de consumo e manter recusa explícita para pedidos de Core até a retirada das opções novas. Não converter silenciosamente o pedido em laboratório.

## Segunda passagem · abertura ligada à CLI

Árvore em `1ea33c51` com mudanças paralelas preservadas. A passagem anterior registrou a fronteira tipada antes da ligação. O despacho de [cli/mod.rs](../../../src/interfaces/cli/mod.rs#L103) agora escolhe essa fronteira para profile e para run com extensões. Com keystore e telemetry, [opening](../../../src/interfaces/cli/profile/opening.rs) entrega ao [Core](../../../src/core/app/activity/visual/profiling.rs#L46) uma única solicitação de abertura. O destino segue intacto para verificação na autoridade de instalação. Sem telemetry, o pedido explícito ao Core continua indisponível. As combinações históricas de laboratório mantêm seu coletor.

A superfície de execução é mais estreita que a gramática. Agregado e detalhado (`--deep`) devolvem o JSON de abertura em stdout, com ou sem `--json`. Exemplos elegíveis são `aether run org.videolan.vlc --profile --profile-source core --json` e `aether profile org.videolan.vlc --profile-source core --deep`. Trace, métricas, foco seletivo, escopo, duração mínima, HTML e destino de arquivo têm recusa USAGE antes de abrir. Um pedido não aceito não vira coleta genérica. Os exemplos de gramática na primeira passagem descrevem a intenção analisada. Não declaram suporte às opções recusadas. Sem teste de aplicativo nesta passagem.

### Revisão por método

| Local | Responsabilidade, repetição e limite |
|---|---|
| cli/mod.rs · run, run_profile_request | run separa a cauda antes da tradução natural apenas nos dois verbos. Um retorno terminal impede a segunda execução. A rota sem extensões continua até o parser comum. run_profile_request concentra o cfg, sem sondar o filesystem |
| cli/mod.rs · parse_launch, default_launch_regime | Extraída a escolha antes embutida em parse_launch. A abertura comum e a instrumentada usam QuickCore no bundle e Regime::default no restante quando o usuário não especifica o regime |
| profile/mod.rs · launch | Liga o callback do Core ao despachante já usado para o laboratório. Construir o callback não dispara a abertura |
| request.rs · duration_ns, is_extension | Fatores em ns verificados sem ponto flutuante. O predicado delimita a gramática específica. A varredura por palavras novas não resolve pacotes ou permissões |
| request.rs · Extensions::core_only, source, parser_error | Só opções exclusivas alteram a origem implícita. A decisão é guardada na resolução. Erros de tradução de Core têm texto estático. O laboratório preserva suas mensagens antigas |
| request.rs · Extensions::split | Uma busca localiza a primeira extensão. Sem ela não copia argv. Quando existe, reaproveita o prefixo uma vez e extrai os modificadores sem remontar um segundo vetor de comando no caminho misto. Métricas duplicadas não geram duas ativações |
| request.rs · Extensions::resolve | Reutiliza parse_base para os argumentos comuns. Valida conflitos e move as strings para o pedido final. A validação sintática por REGIMES e a conversão por Regime::parse são limites distintos, de vocabulário CLI e tipo admitido pelo runtime |
| request.rs · canonical, parse_profile_command, parse_run_command | canonical recebe forma tradicional, a abreviada reutiliza a tradução de profile e a mista a de run. As formas sem extensões dispensam vetor de normalização novo. Continua uma inspeção linear de marcadores nos dois níveis do run comum para manter o parser canônico independente e impedir aceite silencioso quando usado diretamente. Não há segunda tradução natural para pedidos com destino selecionado |
| options.rs · parse_run_args, parse_base, collector_app_key | O primeiro delega à normalização. O segundo compartilha leitura de alvo, foco, formato e recusas antigas sem duplicar o parser. A restrição QuickCore das ferramentas e o mapa de sete alvos ficam no laboratório. Não se consulta o mapa no Core |
| report.rs · run_profile, run_profile_with | O primeiro conserva o comportamento sem backend e o controle negativo. O segundo despacha por variante com callback FnOnce. Uma recusa do Core não chama laboratório |
| report.rs · run_lab, print_summary | O corpo antigo preserva os scripts, verificações, destino e saída textual. Não reutilizar print_summary no perfil do Core. As limitações históricas do laboratório, inclusive a seleção anunciada que não chega ao Python e diretório compartilhado, seguem documentadas em [performance](performance.md) |
| opening.rs · run, supported_mode | run injeta os dois canais e a função de produto. supported_mode valida o conjunto efetivo antes de tocar o aplicativo. A correspondência exaustiva impede converter um nível futuro em agregado por engano |
| opening.rs · execute | Converte o regime e chama o Core uma vez. Propaga sucesso ou CHILD_FAILED com o relatório, REJECTED para recusa e HOST para indisponibilidade ou falha de saída. Usa os bytes de JSON saneados pelo produtor sem copiar estruturas ou construir JSON paralelo. Um erro de escrita física pode deixar prefixo em stdout e sempre retorna falha |

Os auxiliares args e intent constroem argv sintético. Cada um dos sete testes tem o oráculo próprio nas duas tabelas de evidências. Nenhuma fixture deve iniciar o binário do app ou o laboratório. A saída padrão única pressupõe que o Core e os processos filhos não imprimam conteúdo adicional no canal reservado. A integração real ainda precisa verificá-lo. O contrato tipado do produtor é a fronteira de saneamento. A CLI não interpreta JSON arbitrário nem refaz as verificações de identidade. A avaliação de Settings, launcher e das formas de explain ou conclusão permanece independente da prova focal.

### Segunda série de TDD

Mesmo ambiente, diretórios e convenção de evidência. Um teste por execução, 12 filtrados, nenhum ignorado. O controle inicial retornava HOST sem abrir. A implementação entrega o callback exclusivamente depois das recusas sintáticas. Na refatoração o filtro das capacidades foi concentrado em supported_mode e a normalização de argumentos passou a evitar as cópias descritas acima. O libtest registrou 0,00 s na resolução exibida.

| Caso | Desvio e controles | Red 101 | Green 0 | Refactor 0 |
|---|---|---|---|---|
| P245-01E core_writes_one_json | HOST no caminho elegível. Conferir alvo, regime explícito e default, dois modos, uma linha JSON, stderr vazio, OK e CHILD_FAILED | 170454.RdMcSbIx | 170536.VcZmq1NG | 170739.75qUd4ts |
| P245-01F unsupported_never_launches | HOST genérico no pedido sem suporte. Exigir USAGE e impedir qualquer chamada de abertura | 170457.lDeURlKD | 170538.pALrJSlg | 170742.OvRjktWW |
| P245-01G errors_are_private | HOST em vez de REJECTED na recusa. Conferir sentinela privada, indisponibilidade e destino de saída curto | 170500.Gj8ojy50 | 170540.ZvIoUDoW | 170744.DPiNTMhi |

Compilações isoladas com status 0 em 170450.PTgdKz66 (cinco avisos de parâmetros não utilizados no controle), 170530.PjCu0P8B e 170722.IWhJVJuo. Após a refatoração comum, recompilação sem telemetry em 170745.YeLfvATS e repetição focal seletiva A–D em 170749.dgoqeNOm, 170751.jc4S4vcl, 170753.8u5yIH4g e 170758.6R3NWNLM, todos com status 0.

No segundo harness privado `target/p245opening.XW3et4UG`, copiar o harness da primeira passagem e acrescentar este módulo de tipos, usando as linhas da revisão ensaiada. O ponto de entrada real do Core fica proibido pela sentinela de teste. O caso injeta sua própria função em execute. Esta montagem verifica os módulos da pasta profile, o tradutor e a assinatura do adaptador. Não compila cli/mod.rs inteiro, não executa launch_profiled real nem substitui a integração no produto.

```sh
d2=$(umask 077; mktemp -d target/p245opening.XXXXXXXX)
cp "$d/harness.rs" "$d2/harness.rs"
python3 - "$d2/harness.rs" <<'PY'
from pathlib import Path
import sys
def piece(path, start, end):
    return '\n'.join(Path(path).read_text().splitlines()[start-1:end])
with Path(sys.argv[1]).open('a') as f:
    print('pub mod activity {', file=f)
    print(piece("src/core/app/activity/regime.rs",26,46), file=f)
    print('}', file=f)
    print(piece("src/core/services/telemetry/activation.rs",16,21), file=f)
    print('pub use Mode as ProfileMode;', file=f)
    print('pub fn launch_profiled(_: &str, _:Regime, _:ProfileMode) -> std::io::Result<(bool,Vec<u8>)> {panic!("unexpected production launch")}', file=f)
    print('}', file=f)
PY
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal env CARGO_MANIFEST_DIR="$PWD" rustc --remap-path-prefix="$PWD/"= --edition 2024 --test --cfg 'feature="telemetry"' --cfg 'feature="keystore"' "$d2/harness.rs" -o "$d2/harness"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal "$d2/harness" interfaces::cli::profile::opening::reconstrucao_opening::core_writes_one_json --exact --nocapture
```

## Integração direta de abertura

Com keystore e telemetry, `aether profile <alvo> --profile-source core` e `aether run <pacote> --profile --profile-source core` usam o fluxo de abertura de uma instalação admitida. O modo padrão é agregado. Com `--deep`, detalhado. O consumidor aceita o foco padrão all e JSON em stdout. Rejeita filtros, métricas, escopo, duração mínima, HTML, trace e arquivo antes de iniciar o processo. Sem escolha explícita ou opções exclusivas a rota segue no laboratório. O Core indisponível recusa sem fallback.

[Ticket::admitted](../../../src/core/app/activity/visual/profiling.rs) confronta descritores e titular sob reserva e lease e compara o recibo com a admissão. Uma solicitação de 24 bytes de entropia fornece a geração privada de sessão e, em bytes disjuntos, um identificador exportável. A captura direta não arma o disco nem cria outro observador. O vínculo local entre campos de sessão não autentica processos remotos. O evento launch.admitted começa após a resolução do catálogo e observa o trecho da thread atual até o retorno. Ainda faltam integração multiprocesso, Settings e launcher, próxima abertura e prova com aplicação real.

P245-DIRECT via focused.py. Compilação inicialmente bloqueada em 170311.OhI41fdQ por incompatibilidade transitória no inventário de APK. Red 170348.BIhUrlw7, callback indevido. Green 170431.T7DC2KMO e Refactor 170713.0U6oy9dP, 1 passou e 1.519 filtrados. Rechecagem 171937.7fbLtCP4, 1 passou e 1.520 filtrados. P245-01E em 170906.3aWNXv1z compilou o binário de teste, 40 avisos. No mesmo executável, nomes exatos A 171010.VclrdUFy, B 171010.eKqJcQwd, C 171010.aaCndLF9, D 171010.pp46jHsS, F 171010.WtUOSiai e G 171010.d4U9G9ZV passaram individualmente. Os IDs em cases.tsv permitem repetir isoladamente via focused.py. Compilação rápida `cargo check --locked --lib --no-default-features` 171201.ikze3tNB, 110 avisos, e `cargo check --locked --bin aether --features keystore` 171209.nHiP38ee, 9 avisos, ambas com código 0. Parte da API de controle permanece sem consumidor.
