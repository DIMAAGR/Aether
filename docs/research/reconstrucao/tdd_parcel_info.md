# AET-247 · Serialização de respostas de pacote

Plano de unidade sobre 7beafa17. Editar somente package/parcel_info.rs quando autorizado. O arquivo de teste tests/reconstrucao/parcel_info.py reúne os novos pilotos da classe ParcelInfo. Compilar com rustc --edition 2024 o módulo de produção em isolação e seus codecs Wire e Bundle locais. Os tipos vizinhos necessários são extraídos diretamente, sem incluir scripts, estado ou código de aplicativos. Não abrir dados de pacotes instalados. Legado de leitura em cfg(test) permanece intacto. Os pilotos não executam aquela configuração.

1. R247-PIF1 test_string8. Comparar o enquadramento com comprimento, NUL e preenchimento independente, incluindo nulo, vazio, UTF-8 multibyte e NUL embutido já aceito na escrita. Instrumentar a função de String8 central, exigindo uma chamada por campo do adaptador. A leitura permanece com validação própria no teste congelado.
2. R247-PIF2 test_arrays. Verificar que uma lista de dois providers compartilha exatamente a primeira ApplicationInfo da lista, com prefixo arbitrário, e que o comprimento da referência é a distância desde o primeiro marcador. Exercitar typed com SharedLibraryInfo presente, pathPermissions e uriPermissionPatterns nulos, vazios e preenchidos. Exigir seis entradas no mesmo emissor genérico durante a gravação dessa lista. Manter a gramática da lista vazia.
3. R247-PIF3 test_filter. Comparar cada byte do filtro com duas ações e até 32 categorias distintas mais repetições invertidas. Preservar ordem da primeira ocorrência, ausência de categorias, prioridade, order e campos ausentes. Limite de uma alocação auxiliar, sem realocações, com saída pré-alocada.
4. R247-PIF4 test_metadata. Verificar manualmente os campos de ItemInfo, o tamanho do Bundle, as tags, as palavras seguintes e a ordem de hash Java com colisão Aa e BB. Incluir NaN por bits, inteiros negativos, booleano, texto suplementar, NUL e vazio. Manter ordenação estável e entrega das fatias emprestadas ao emissor Binder. Orçamento de zero alocações no caso vazio, uma no numérico e três nos exemplos misto e de 16 strings curtas, com Writer pré-reservado.
5. R247-PIF5 test_permissions. Verificar separadamente duas declarações projetadas, uma de plataforma com background e uma de aplicativo sem ele. O controle lê o enquadramento externo do pacote, o tamanho e a presença por posição e o início das solicitações e flags depois do vetor. Conferir ambas as formas com montagem independente. O caso distingue conjunto nulo da consulta direta e conjunto vazio da declaração incorporada. A decisão de alterar os campos incorporados exige autorização específica.

Os contadores de chamadas estão no harness, sem símbolos de produto. As métricas medem operações e alocações de um fluxo delimitado. Nenhum resultado sugere um ganho de tempo antes da validação em lote. Reversão por unidade de método, preservando controles e sem conversão de dados persistentes. Não mudar a política de acesso de PathPattern.

## Red antes da alteração do produto

29/12/2026, macOS 27.0, rustc 1.100.1, Python 3.11. Execução serial, processo próprio e temporário privado. Alterar o último seletor para cada caso.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.parcel_info.ParcelInfo.test_string8
```

| Caso | Red, saída 1 após compilação | Observação |
|---|---|---|
| PIF1 | 001804.GlhhCG9q | 0 de 8 delegações de String8 após conferir bytes |
| PIF2 | 001807.lv0g6adk | 0 de 6 entradas no emissor comum após conferir bytes e distâncias |
| PIF3 | 001810.VklCvioC | (0,0), (2,0), (33,3) para 0, 1 e 32 categorias |
| PIF4 | 001811.YZOu6MzR | (0,0), (2,0), (4,1), (18,16) para vazio, numérico, misto e 16 textos |
| PIF5 | 001813.3QgUociF | Os controles diretos, vetor nulo e vetor vazio passaram. A primeira entrada rica perdeu o grupo e a permissão de fundo e zerou o recurso de descrição |

Os pares registram alocações e realocações no medidor reutilizado do piloto wire_text. Delimitar no teste duas informações distintas de PIF5. Ausência de declarações e vetor vazio não podem criar permissões automaticamente por causa da presença de solicitações. A entrada comum da fixture já chega sem background. A filtragem desse campo a partir do manifesto, o ajuste do bit instalado e a seleção por flags pertencem a outros componentes e não são exercitados pelo recorte.

## Diferencial aplicável e limites

Em fase de validação aprovada, preparar APK próprio do laboratório com grupo literal, rótulo, descrição por recurso, duas declarações distintas e uma solicitação. Conferir no AVD android-15.0.0_r1 as três consultas getPermissionInfo, getPackageInfo e getInstalledPackages. Comparar no Aether grupo, recurso, dono, flags e extensão do vetor, inclusive sem GET_PERMISSIONS e para pacote indisponível. Ler a descrição com recursos do pacote. Testar o campo background de plataforma por entrada conhecida de sistema, sem presumir que um aplicativo externo possa declará-lo. A API Java normaliza nulo e vazio para o conjunto de certificados, portanto conferir também os marcadores no Parcel da captura de laboratório. Os casos de vizinhos e serviços já inventariados em [pacotes.md](pacotes.md) não discriminam os campos perdidos. Nenhuma fixture anterior alterada. Não houve boot ou execução diferencial. As fontes da tag estão em [revisao_parcel_info.md](revisao_parcel_info.md).

## Green e Refactor

O lote de implementação partiu de 58a3a4a5. Não houve diferença de parcel_info.rs frente à revisão dos Red. Mesma receita e seletores exatos. Todos os resultados da tabela têm saída 0.

| Caso | Green | Refactor | Resultado |
|---|---|---|---|
| PIF1 | 002355.hdysQIxV | 002428.PLjhq4Pn | 8 chamadas ao emissor String8, bytes preservados |
| PIF2 | 002402.YthlNYLK | 002430.XJijCiw4 | 6 entradas no emissor único, referência relativa e campos adjacentes preservados |
| PIF3 | 002406.MLCEcr7Q | 002431.IhuMM84k | zero sem categorias e no máximo uma alocação sem realocação nas listas selecionadas |
| PIF4 | 002407.RvRcuxvX | 002432.QpPzHPcW | (0,0), (1,0), (3,0), (3,0) com os mesmos bytes |
| PIF5 | 002408.NbSVngUm | 002434.t2Sz4fTE | dois elementos ricos, vetor nulo, vetor vazio, campos seguintes e dois marcadores finais aceitos |

Na refatoração, write_metadata passou a reservar um único espaço para unidades UTF-16 e intervalos apenas para textos. O clone do iterador percorre referências para somar tamanhos sem copiar strings. O mesmo filtro na mesma ordem fornece exatamente um intervalo por MetaValue::String, inclusive vazio. Um bloco teve somente a indentação alinhada depois da última execução, sem nova compilação. O módulo de cinco testes legados manteve a soma SHA-256 190fadcb24696d0d6f8d940722a0eaacacd63c776339935445287a420f490fd0 nas leituras do corte e da refatoração. Nenhum teste legado foi executado.
## Preparação do diferencial em 29/12/2026

[Fixture e comparador](../../../tests/reconstrucao/differential/parcel_info/README.md). PIF6 `tests.reconstrucao.differential.parcel_info.captures.ParcelCaptures.test_captures` com capturas sintéticas, Red 003351.Ql6DTI6u, Green 003413.1cmluDqX, Refactor 003427.GbktH1Pn. Em macOS arm64, JDK 25, API 35 e Build Tools 36.1.0, `sh tests/reconstrucao/differential/parcel_info/build.sh "$out"` com saída absoluta inédita e `JAVA_TOOL_OPTIONS="-XX:ActiveProcessorCount=1 -Xmx384m"` completou a construção e a verificação do alinhamento. Recibo 003904.6AnzXVEc, prefixo run-20261229-. SHA-256 local sem assinatura `6536408836ac219397340334533380228c1e9a8fa7a7deda75bb2328a9709e8f`. Sem assinatura, instalação, boot, execução da Activity ou resultado diferencial. Usar o mesmo APK assinado nos dois destinos durante a validação autorizada.
