# AET-244 · CAT12

Plano após [triagem](triagem_cat11.md), b3f0ac01, 29/12/2026. Emissão de referência 062332.6RlYSG1Y e 062336.NeunbkES. Há sete importações locais de variantes do enum FixturePrincipal e dois usos externos de io::ErrorKind. Não tratar enum como módulo ou aprovar por grafia. Provar reexportação e acesso. Conservação da política do grafo e de escopos imprecisos prevalece sobre redução numérica.

1. enum_local_glob. Enum ativo com variantes de valor e construtor em módulo privado por reexportação pública. Reproduzir aliases de Principal, super::*, posição em bloco e ordem independente da declaração. O construtor com nome de observador substitui o import preexistente no escopo do bloco, sem mascarar chamada elegível no escopo irmão.
2. enum_glob_limits. Configuração falsa ou ativa em variante, condição desconhecida, inacessibilidade de alias, enum e caminho, alvo externo e colisão entre globs. Preservar importação explícita local que vence o glob. Não resolver alvo sem prova.
3. enum_glob_policy. A política da arquitetura usa apenas módulos como alvos de glob. A nova fronteira não pode alterar a emissão ou as recusas do grafo.

Usar apenas sintaxe artificial no TDD e comparar as duas raízes reais depois, sem executar produto, alterar políticas, gerar aceites ou tocar nos oráculos anteriores.

## Reprodução

macOS 27.0 arm64, Rust 1.100.1, binário do analisador, target local aquecido e processo serial. Recibos run-20261229-. Definir seletor de acordo com o método na tabela. Para a recontagem usar lib, depois bin. O segundo comando apenas executa a ferramenta de inspeção.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo test --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- "sites::tests::$seletor" --exact
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo run --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- --sites "$raiz" keystore telemetry
```

| ID | Método | Antes | Primeiro Green |
| --- | --- | --- | --- |
| R244-GL1 | enum_local_glob | 062540.mMWGIAUp | 062628.h5bC6sgX |
| R244-GL2 | enum_glob_limits | 062544.G2AElxJV | 062631.2nCaJU40 |
| R244-GL3 | enum_glob_policy | 062544.c1xFrcNS | 062631.iNjsilS8 |

GL1 e GL2 retornaram 101 antes da mudança, com recusas de alvos legítimos e atribuição errada das chamadas launch.room e images.hash à função importada, mesmo com o construtor mark no escopo. GL3 é o controle de preservação da política com saída 0 já na origem. Cada execução isolou um caso e filtrou 32. Todos passaram na primeira implementação. Em 062637.9sixkNAg e 062642.MmAqXfv0, a contagem preliminar mostrou diferença de sete globs e seis marcas de inatividade por condição antes não visitada no nível de variante.

Um controle negativo adicional em GL2 detectou em 062655.ZDLYXUxZ, saída 101, que o acesso direto ao enum privado era recusado, mas uma reexportação pública indevida do mesmo enum passava. A fonte sintética deliberadamente inválida como crate exercita a obrigação de recusa do passe estático.

## Decisão e controles finais

Em layers/resolution.rs, enum_source só atende o passe de sites. Resolve cada trecho com a visibilidade do importador e confere a exposição da folha no ponto de reexportação. Um caminho público pode passar por uma organização interna privada sem conceder acesso direto ao módulo privado. Um alias não pode ampliar o alcance da folha reexportada. A caminhada inclui os escopos de bloco, super, self, crate e aliases locais. O orçamento de 32 passos de origem por consulta limita a descida recursiva. Falta de alvo, alias não único, forma externa ou estouro do orçamento mantêm pendência. Em caso de colisão de nomes publicados, o registro de ambiguidade continua sendo produzido pelo mesmo mecanismo de expansão de globs. É uma solução conservadora sobre árvore sintática, sem inferência de tipos, expansão de macro ou pretensão de reproduzir o resolvedor integral da linguagem.

O controle de reexportação indevida passou em 062745.YmsizJmk. No Refactor, sites.rs aplica a seleção ternária uma vez por variante de enum, visita os membros ativos e conserva evidência de cfg falsa ou desconhecida. Se houver escolha incerta, nem mesmo um subconjunto do enum é registrado para resolução de glob. A tabela de construtores em layers.rs permanece separada dos módulos e nunca é populada pela coleta da política de camadas. Reutiliza-se a expansão até ponto fixo e a precedência explícita sobre glob. A memória extra é proporcional aos nomes ativos de variantes e suas importações materializadas. Só os alvos que não são módulos passam pela busca de enum. A coleta é offline.

Resultados finais GL1 062814.KF7UqsD7, GL2 062817.rV4O658Y e GL3 062817.nqURfzFY. Cada caso novo retornou 0. Não se executaram testes históricos, política contra a árvore inteira ou bateria.

Recontagem 062819.4oB5XYyE e 062824.AGYenL6O. A comparação por multiconjunto via ctx_execute encontrou a saída bin inalterada e exatamente os sete registros locais retirados em lib, nas posições de [triagem](triagem_cat11.md). Permaneceram os dois io::ErrorKind externos e todos os demais tipos de lacuna. Seis novas entradas de inatividade correspondem a variantes condicionais em platforms/macos/thread_pointer/strategy.rs:26,29,32,78 e android/display/surface_flinger/app_layers/mod.rs:54,57. Não mudou nenhuma das 50 linhas de chamada. Entre a primeira e a segunda recontagem, sete registros de arquivo mudaram de tamanho por outras edições na árvore ativa e 22 registros de corpos foram substituídos por 27. A primeira recontagem manteve os arquivos e os corpos da referência. Não extrapolar paridade de bytes de checkout entre rodadas.

O saldo da última emissão é de 6080 corpos e 129 lacunas em lib, 239 e 67 em bin. Permanecem 196 registros de incerteza (166 macros opacas, 22 macros de item, dois globs externos, cinco receptores e um sombreamento). Os sete vínculos de importação explicam resolução de nomes. Não geram revisão de operação, decisão de exclusão, prova de exercício ou medida de cobertura.
