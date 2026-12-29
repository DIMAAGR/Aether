# AET-244 · Contexto do iterador e do corpo de for

Plano motivado pela [triagem de closures](triagem_macro_templates.md#onde-já-há-sinal-e-onde-falta). A construção do iterador pertence ao contexto externo. O padrão vincula nomes para o corpo. O corpo herda esse contexto e acrescenta um laço. Preservar multiplicidade e ordem dos marcadores de contexto de laços aninhados, o contexto próprio de closures, o comportamento de while e os vínculos externos depois do for. Essa classificação sintática não promete uma chamada em execução, quantidade de iterações ou frequência de consumo do iterador.

* R244-FOR1 sites::tests::for_iterable_context. Expressão iteradora externa, map com closure, corpo e condição de while, marcador depois do laço e condição de ramo externo.
* R244-FOR2 sites::tests::for_nested_scope. Iterador interno em laço externo, corpo aninhado com dois laços, sombreamento do padrão somente no corpo, saída do escopo e restauração.

## Implementação e evidência

Em [Walk::visit_expr](../../../tools/architecture/sites.rs#L715) a expressão f.expr passa pela visita no contexto corrente antes do escopo loop, assim como no [inventário de chamadas](../../../tools/architecture/calls.rs#L387). Somente o padrão e a visita do bloco entram no escopo adicional. Nenhum novo percurso, efeito em código do produto, leitura de arquivos externos ou redução de incertezas por regra. Os novos métodos usam fontes sintéticas em diretório privado. Ambiente macOS 27.0 arm64, Rust 1.100.1. Comandos por seletor completo em série e depois por raiz, lib e bin, com prefixo de recibos run-20261229-.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo test --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- "$seletor" --exact
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 nice -n 15 cargo run --locked --offline --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target -j1 --bin architecture -- --sites "$raiz" keystore telemetry
```

| ID | Red | Green | Refactor |
|---|---|---|---|
| R244-FOR1 | 072631.OvW0UtHs | 072639.Hm4Q28CD | 072650.ad9Sj2Bv |
| R244-FOR2 | 072633.vtS8giLK | 072640.oSOJifC8 | 072654.3XjeSsgD |

Cada Red saiu com 101. FOR1 detectou loop em vez de direct, loop,closure em vez de closure e branch,loop em vez de branch. FOR2 encontrou loop,loop em vez de loop na construção interna. Green e Refactor saíram com 0, um aprovado e 37 filtrados por seletor. No Refactor a prova passou a comparar também a espécie point ou span do marcador e o comentário de produção explicita a fronteira do padrão.

Emissões lib 072701.2c36nHhd e bin 072710.Jl0FZ4Nq, ambas com saída 0. Respectivamente 6.093 e 239 corpos, 129 e 67 lacunas. Contra [FWD](tdd_sites_forwarder.md) 072036.W8nCZ7Qo e 072041.3JAqEESc, os multiconjuntos de site-call completos (38 e 12) e site-forwarder (um e zero) permaneceram idênticos, inclusive os contextos. Nenhum desses 50 candidatos reais estava sob loop. O controle positivo do ajuste vem das duas fixtures, sem inferir efeito mensurável em produção. A árvore ativa teve cinco diferenças de tamanho de site-file na lib e reposicionamento de sete lacunas em lmkd/settings.rs. Não houve delta de lacunas na bin. Comparação de recibos via Context Mode local, consultas de origem reaproveitadas da triagem e resumo Git por daily/RTK. Nenhum teste legado ou bateria executada.
