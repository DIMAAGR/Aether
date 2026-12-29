# AET-244 · Origem léxica do formatador de bloco

Plano sobre edb8dc45 conforme [triagem](triagem_sites_f8e8.md#corte-mínimo-proposto-para-o-formatador-local). O line! em cli/inspect.rs encaminha tokens a writeln! e não pode ser classificado só pelo nome. Conservar a pendência por declaração e uso. Associar a localização do uso à origem candidata no mesmo arquivo por motivo de site-gap sem acrescentar colunas. Percorrer argumentos sintáticos apenas na forma reconhecida, com a pilha de macro-arg já recusada por CAT e OP. Nenhuma inferência sobre a expansão de writeln!, quantidade de avaliações ou cobertura.

1. R244-FWD1 sites::tests::local_format_origin. Provar origem anterior, nome alternativo, posição do candidato original dentro de expressão, bloco, proteção contra exposição de literais e isolamento entre funções. Somente nomes de etapas permitidos podem aparecer.
2. R244-FWD2 sites::tests::local_format_barriers. Uso antes de definir, qualificação, escopo filho e restauração, redefinição descartando ou repetindo, braço extra, cfg incerto ou inativo, invocação malformada sem prefixo parcial. Conservar lacunas e impedir conclusões a partir de definições ambíguas.

## Decisão e escopo

Em [sites.rs](../../../tools/architecture/sites.rs) format_forwarder compara recursivamente identificadores, delimitadores, pontuação e junção dos tokens de um braço completo com a forma conservadora do CLI. Aceita um ponto e vírgula final do braço. Não procura substrings. O identificador declarado pode mudar, os identificadores internos arg, out, writeln e unwrap fazem parte desta forma estrita. Uma variante sintaticamente diferente continua pendente sem esse vínculo.

O visitante guarda na pilha de bloco as declarações explícitas de macro_rules! em corpo. Uma definição inativa não ocupa o nome. Uma definição com seleção duvidosa, atributos ou forma divergente encobre o candidato anterior. Ao sair, a pilha volta ao comprimento de entrada. A busca format_origin usa o nome local não qualificado mais recente após a declaração. A expressão de argumento é visitada no span original sob macro-arg somente quando a lista completa de expressões é analisável. O motivo local-format-forwarder@linha:coluna remete à declaração candidata na mesma fonte. A declaração mantém macro-item e cada invocação mantém site-gap. O vínculo apenas explica uma rota léxica visível. Não resolve expansão gerada por outra macro, higiene, writeln! sombreado nem efeitos em execução. Não há importação de arquivos ou divulgação de tokens.

Sem impacto no executável do produto. A ferramenta paga pela comparação de forma em declarações locais e busca inversa nas definições visíveis, com saída rápida quando a pilha está vazia. A análise dos argumentos usa o mesmo limite de profundidade existente. CAT e OP mantêm a recusa de aprovação de macro-arg, sem alteração de contrato ou redução de lacunas.

## Evidência

macOS 27.0 arm64, Rust 1.100.1, perfis sem debug e incremental, diretório temporário privado da fixture. Execução serial com o target já existente. Nenhum teste da biblioteca do produto, legado ou bateria. Cada seletor é sites::tests:: seguido do nome da coluna. Para as emissões, raiz igual a lib e depois bin.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo test --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- "$seletor" --exact
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo run --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- --sites "$raiz" keystore telemetry
```

| ID | Seletor | Red | Green | Refactor |
|---|---|---|---|---|
| R244-FWD1 | local_format_origin | 071947.PO6gK0pn | 072011.0z0wTgnB | 072027.7LMrGQk9 |
| R244-FWD2 | local_format_barriers | 071950.SODPfJTk | 072014.AB5bBNeL | 072030.CKFy9hBH |

Prefixo run-20261229-. Cada Red retornou 101. O diagnóstico não vinculava nenhuma das três invocações esperadas em FWD1 nem a única válida em FWD2. Cada Green e Refactor retornou 0, um aprovado e 35 filtrados. A refatoração retirou a cópia intermediária dos tokens em vetor e isolou a busca de origem.

A emissão lib 072036.W8nCZ7Qo observou 6.091 corpos, 38 chamadas, um encaminhamento de transporte e 129 lacunas. A emissão bin 072041.3JAqEESc observou 239 corpos, 12 chamadas, nenhum encaminhamento de transporte e 67 lacunas. Ambas retornaram 0. Contra 064349.vRBrxzZn e 064355.RL3v6Crq os multiconjuntos de site-call e site-forwarder são idênticos. Na lib não houve diferença de site-gap. Na bin 14 diagnósticos opaque-macro de inspect.rs nas linhas 41, 42, 43, 47, 53, 54, 59, 65, 81, 86, 89, 92, 99 e 141 passaram a apontar para 35:5. Permanecem 196 incertezas. A diferença de sete corpos da lib entre as revisões não equivale a novas operações revistas. A comparação por recibos não atesta imutabilidade integral da árvore no intervalo entre comandos. Conferência de fontes e logs pelo Context Mode local, resumo Git e listagem por RTK.
