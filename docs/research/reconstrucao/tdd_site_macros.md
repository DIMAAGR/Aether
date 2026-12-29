# AET-244 · CAT13-A e CAT13-B

Plano em ea1c5ca1 após [triagem](triagem_cat13.md). Não produzir prova por presença em argumentos. Preservar o modo --calls e o grafo. Fontes de teste inventadas sem expansão, compilação do produto, leitura de argumentos como arquivos ou acesso a dados do usuário.

* matches_guard. Em --sites, separar o valor, o padrão e a guarda de matches!. Preservar nomes sombreados e desfazê-los ao sair. Cobrir or-pattern, vírgula final, caminho qualificado, macro homônima que descarta ou duplica uma expressão, mensagem de assert!, contexto aninhado e gramática inválida.
* SiteCatalog.test_macro_pending. Impedir promoção direta de corpo com candidato em argumento, mesmo com hashes e prova coerentes. Preservar decisão parcial e pendência. A soma de lacunas do produtor não é a contagem de argumentos de macro.
* Operations.test_macro_pending. Mesmo com witness consistente, recusar atribuição de tempo ou ocorrência a um candidato macro-arg. Aceitar a revisão de uma posição comum independente no mesmo corpo, sem promover a macro ou concluir a variante.

Os nomes qualificados Python são tests.reconstrucao.site_catalog.SiteCatalog.test_macro_pending e tests.reconstrucao.site_operations.Operations.test_macro_pending. Red no catálogo 063654.H1u5akDc, saída 1 com promoção indevida nos três contextos. Red no vínculo 063655.2sfR0UWC, saída 1 por aceitação de timed_bytes e mark em contexto de argumento com prova sintética válida. As fixtures de verificação são recibos fabricados para testar o contrato do consumidor independentemente do gerador.

Reprodução individual no diretório raiz, recibos run-20261229-. A execução Rust usa apenas o pacote de análise e target já construído. Seletores Python executados em separado com a variável seletor.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "$seletor"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo test --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- sites::tests::matches_guard --exact
```

Green Python 063814.fxuBMthI e 063815.hYFHRBxk. Refactor 063825.SAChCulm e 063825.GNBIiU3c. Na ordem do catálogo e depois da operação, todos retornaram 0 com um único caso. Em site_catalog.requires_expansion a presença de macro-arg em qualquer posição da pilha de contexto impede atribuição de cobertura direta pelo documento externo. O catálogo mantém o registro, aceita pendência e permite revisão parcial. site_operations.inspect usa o contexto da chamada original conferida e recusa a associação explícita. As demais chamadas ainda podem ser vinculadas por um documento que deixe o candidato sem decisão. Uma declaração inválida continua reprovando o documento em vez de ser descartada silenciosamente. Nenhuma alteração de esquema ou reinterpretação de site-gap.

O custo de validação adicional só aparece no analisador para corpos ou posições que receberam parecer. A separação do contexto percorre a sequência de marcadores, não arquivos de origem ou argumentos impressos. O vínculo de prova é conservador mesmo para macro conhecida. Uma futura promoção exige evidência de expansão e versão de contrato que a represente.

## Resultados e decisões

Ambiente macOS 27.0 arm64, Rust 1.100.1 e Python 3.11.6. R244-MA2 corresponde ao catálogo Python e R244-MA3 ao vínculo de operação dos registros acima. R244-MA1 é sites::tests::matches_guard. O Red de 063843.7ZituZ1U retornou 101. O gerador encontrou três dos seis candidatos esperados e ignorou as guardas. Green em 063900.cVsMffcd. Reforço em 063911.tMo8Zx7Z com um caminho alloc::matches! não previsto, saída 101. A via compartilhada de argumentos ainda aceitava o valor isoladamente. Em 063920.jzlWyPwg passou a exigir a gramática completa nos caminhos suportados ou produzir opaque-macro, sem aceitar o candidato parcial. Refactor em 063935.aNuEONon e repetição do controle novo CAT4 em 063937.ipbS8JwD (mesmo comando trocando o seletor por sites::tests::macro_boundary). Cada sucesso retornou 0, um teste aprovado e 33 filtrados.

Em tools/architecture/sites.rs, match_arguments aceita a forma simples e caminhos std ou core. Consome todo o argumento antes de visitar a expressão. O padrão usa a gramática de alternativas com separador inicial opcional. Somente na guarda seus nomes sombreiam os do escopo externo. A atribuição do contexto passa por macro-arg e acrescenta branch na guarda, inclusive se a macro for aninhada. O limite de profundidade e a restauração da pilha são comuns aos demais argumentos. A leitura de padrão acha vinculações, não trata construtor como função observada. Um argumento pode estar numa implementação local homônima que o descarta ou repete. A prova verifica um candidato por posição, sem prometer cardinalidade em execução. Somente o modo --sites ganha a visita adicional da guarda. O inventário --macro-arguments ainda observa apenas o valor de matches! e não deve ser usado como prova de paridade de expansão.

## Recontagem pendente de árvore estável

Não foram executados novos scans reais nesta etapa. Após estabilizar a revisão e o conjunto de fontes, executar na raiz exatamente um comando de emissão de cada vez, usando o mesmo binário do analisador reconstruído por cargo run no target existente.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo run --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- --sites lib keystore telemetry
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo run --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- --sites bin keystore telemetry
```

Conferir o código e os dois fluxos de cada recibo. Comparar os registros por alvo e multiconjunto com 062819.4oB5XYyE e 062824.AGYenL6O, isolando a mudança de origem e posição de outros cortes do produto. Contabilizar separadamente site-call com componente macro-arg, site-gap, posições comuns e candidatos novos de guarda. Só consumir resultados completos em fonte estável com site_catalog.inspect seguido de site_operations.inspect sem documento. A ausência anterior de chamadas nesses contextos é uma referência, não uma meta de contagem. Não transformar reemissão em revisão de operação ou autorização de aceite automático.
