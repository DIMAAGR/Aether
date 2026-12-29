# AET-247 · projeção de componentes do pacote

Base `be2f97b1`. Frente pacotes, onda 1 da AET-241. Somente fatos contados em fixture.

**Contrato.** As respostas do `PackageManager` do pacote próprio mantêm ordem, campos, recusas e bytes. O vínculo de `ApplicationInfo` com UID e pacote continua conferido a cada chamada.

**Mudança.**

* `Manifest::provider_infos` projeta a lista de provedores num percurso. Antes `provider_info` percorria todos os elementos para cada classe. Consumidores: `own_providers` e `complete` com `GET_PROVIDERS`.
* `Element::text` empresta o texto e `Element::is_class` compara o nome qualificado sem criar `String`. Consumidores: `provider_info`, `provider_class` e `declares_component`.
* `PackageAuthority::bound` é o dono do prólogo de vínculo repetido em sete métodos.
* `matching_activity` não projeta outra vez a classe já aceita por um filtro anterior. Uma segunda classe continua gerando recusa por ambiguidade.
* As listas de `components.rs`, `properties.rs` e `state.rs` usam `Writer::inline_list`, que já existia.

Rejeitado: índice de provedores guardado no `Manifest`, porque a consulta ocorre poucas vezes por processo e o índice duraria a sessão inteira.

| Caso | Red | Green | Contagem |
|---|---|---|---|
| R247-CPJ1 `test_every_provider_in_one_pass` | 101253.6B6AmbkY | 101330.MZK6TJFp | 2178 para 130 alocações com 32 provedores |
| R247-CPJ2 `test_authority_without_copies` | 101254.vH1pYztw | 101332.MKoePxjX | 32, 34 e 66 para 0, 2 e 2 |
| R247-CPJ3 `test_qualified_comparison` | 101254.VcPsLZy3 (`is_class` ausente) | 101332.OUqLwlyT | controle de igualdade com `class_name` |
| R247-CPJ4 `test_repeated_filters_of_one_activity` | 101527.cSxAXOT7 | 101527.VrJcdFj6 | 7 para 2 projeções |

Refactor: 101432.brBzM3XV, 101440.tD3IuA1V e 101441.Ldt1QBoN. Preservação: `package_calls` (test_properties, test_metadata, test_states, test_filters, test_search), `package_snapshots` (test_flags, test_service, test_resources, test_activity, test_identity), `package_visibility`, `variant_owners` test_app_info e `binder_refusals` test_sources, todos com saída 0. Só a montagem desses casos foi ajustada.

**Mapa da AET-247 F3, por leitura de código.** Na instalação pela CLI o APK base recebe um hash em `inspect` e outro em `verify_for_storage`. Cada split passa por outline em `splits::read`, `split_profile` e `complete`. O hash após a publicação é legítimo. Os arquivos são de outras frentes ou do mantenedor e foram encaminhados. A prova composta de F3 com base, dois splits e trocas de recibo, UID e geração **não foi escrita** e continua aberta.

**Reversão.** Restaurar os oito arquivos e os três ajustes de montagem.
