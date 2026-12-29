# AET-247 · custo da leitura do manifesto binário

Base `be2f97b1`. Frente pacotes, onda 1 da AET-241. Contagens de alocação em fixture. Nenhum ganho de latência ou memória foi medido.

**Contrato.** `package/axml.rs` valida o documento e entrega eventos com atributos. `manifest/parser.rs::parse_as` e `visibility.rs::Queries::read` percorrem esses eventos uma vez por manifesto. Limites de atributos, texto e profundidade não mudaram.

**Mudança.**

* `Attribute.namespace` guarda `Option<Arc<str>>`. O texto é criado uma vez por documento. Antes havia uma `String` por atributo.
* `utf16_string` decodifica direto para `String`, sem o vetor intermediário.
* `spend` concentra o desconto do orçamento de atributos.
* A pilha de elementos abertos de `parse_as` empresta os nomes dos eventos. `Queries::read` recebe `&[&str]`.

Rejeitado: namespace como enumeração fechada, porque o parser aceita URI desconhecida e a repassa. Rejeitado: emprestar os textos do documento, porque o resultado sobrevive aos bytes.

| Caso | Red | Green | Contagem |
|---|---|---|---|
| R247-AXC1 `test_one_namespace_per_document` | 101100.pu08K59A | 101123.RtnncKN2 | 361 para 243 alocações (241 sem namespace) |
| R247-AXC2 `test_utf16_text_in_one_block` | 101100.tI7UblBi | 101123.afeK1sTV | 2 para 1 |
| R247-AXC3 `test_open_elements_are_borrowed` | 101632.gHiUwW9W | 101651.xFrhMA3d | 84 para 62 com 22 elementos, 64 para 0 com 64 elementos sem significado |

Refactor: AXC1 e AXC2 repetidos após a mudança do parser, 101643.61TEmYXi e 101644.jGvWXcad. Preservação: `package_visibility` test_visibility 101652.nOlPUDYV e `variant_owners` test_manifest 150611.7PdraNq1.

**Limites.** Compilação completa e APKs reais ficam com a coordenação. **Reversão.** Restaurar os três arquivos e o ajuste de montagem dos casos que compilam `axml`.
