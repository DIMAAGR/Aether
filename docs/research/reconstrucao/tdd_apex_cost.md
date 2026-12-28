# AET-247 · Leitura dos registros APEX

Base `29688f39`. Revisão de [role_apex.rs](../../../src/core/app/activity/role_apex.rs) e prova focal em [apex_cost.py](../../../tests/reconstrucao/apex_cost.py#L275). O arquivo de provas já continha a classe Apex. As novas verificações pertencem a RowCost. Nenhum método anterior teve sua assinatura alterada.

## Análise por método

| Símbolo e linha após a alteração | Trabalho por operação e decisão |
|---|---|
| `pinned` 19, `verified_inventory` 22 | Mantidos. O primeiro verifica o arquivo selecionado. O segundo lê o inventário limitado e compara o digest antes de interpretar linhas. O conteúdo autenticado é o dono dos bytes emprestados durante `entries`. |
| `documents` 36, `library_documents` 44, `document_groups` 52, `Payload::tree` 80 | Mantidos. A visita para bibliotecas já compartilha a varredura dos módulos e conserva a precedência de permissions sobre sysconfig. A árvore só abre no primeiro documento relevante. |
| `row_fields` 90, `module_record` 103 | Novos privados. O primeiro consome N campos e verifica se sobrou algum. Uma linha longa demais falha no primeiro excedente. O segundo exige os seis campos do lock, valida a ordem dos módulos e devolve os cinco valores associados. O lock admite espaços ASCII repetidos. O TSV mantém campos vazios e o separador final. |
| `visit_files` 111, uso 118 | O lock antes virava Vec na linha 90 de cada iteração. Agora a linha fornece referências em array de largura fixa. A leitura seletiva do inventário já usa iterador, ignora tipos não selecionados e busca só o digest. Mantida a diferença frente à validação completa durante staging. O fim do lock continua obrigatório após os quatro módulos. |
| `visit_apks` 140 | Mantido. A revisão recebe arquivo, digest e caminho virtual do APK selecionado. O caminho é consumido como str pelo callback. O método não compartilha descritores entre inventários. |
| `entries` 156 | Antes, linhas 140, 152 e 172 criavam Vec de campos, cópia do nome da folha e String temporária de caminho. Agora os sete campos e o nome referenciam o inventário. O caminho é formatado nas duas linhas de saída diretamente com `writeln!`. Mantidos a ordem, o teste do tipo, a verificação de cada arquivo, os rótulos e a exceção restrita a lib64 do módulo tethering. |
| `entries`, travessia final | Antes, linha 184 duplicava o descritor da raiz por diretório esperado. O primeiro componente agora usa a raiz emprestada. Só os descendentes precisam de um descritor próprio. [private_files::entries](../../../src/platforms/macos/private_files.rs#L547) abre uma descrição independente de ponto para enumerar sem mover a posição do chamador. Preservadas as duas ordenações e comparação integral por bytes, tipo e quantidade. Os ancestrais comuns ainda são reabertos em cada caminho. Reutilizá-los entre percursos mudaria a observação de trocas e a retenção de descritores. |
| `write_new` 223, `replace` 226, `active_names` 236, `inventory` 240 | Mantidos. Criar arquivo exclusivo e substituir arquivo existente têm pré-condições diferentes. O prefixo ART antecede os quatro módulos. O caminho de cada módulo é reutilizado na emissão TSV e XML. |
| `stage` 251, uso 309 | A leitura do lock na antiga linha 284 agora chama o mesmo parser da visita. O manifesto anterior já era separado em uma passagem. O registro, o container e a lista são verificados antes da cópia. A segunda passagem por registros e a repetição de `check` atravessam a montagem da árvore. Revalidam identidades antes de publicar. Permanecem o Vec de pares para esse controle e o retorno próprio de `entries` antes da concatenação no manifesto. |

## Resultados focais

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1, edição 2024. Cada método abaixo executou uma vez por fase, com o piloto Rust compilado e executado em diretório temporário privado. Prefixo local de evidência `run-20261228-`. Em cada Red, unittest retornou 1 após a asserção do piloto retornar 101. Green e Refactor retornaram 0 com um caso por chamada.

| ID e método em RowCost | Red | Green | Refactor |
|---|---|---|---|
| R247-AP4 test_fixed_module_fields · 276 | 175736.C2u5DB9f | 175755.rHIuEyYf | 175819.ZyfNe9gz |
| R247-AP5 test_borrowed_entries · 358 | 175737.bvMd0ibb | 175758.57NT4f2w | 175822.evZ6BXLt |
| R247-AP6 test_root_descriptor · 388 | 175738.yRRENYxi | 175758.k03gPXQ6 | 175823.uL58UzeR |

- AP4 extrai os dois trechos de parsing até a abertura do diretório. Uma alocação nova em cada leitor passou a zero. O piloto recusa falta de linha, coluna a menos ou a mais e módulo trocado. Confere espaços repetidos, tabulação e CRLF. Red e Green avisaram sobre valores de estágio sem uso no piloto. A repetição após consolidar `module_record` conferiu também record, container e stat, sem os avisos.
- AP5 executa o corpo de `entries` com uma raiz e 1 ou 64 arquivos. As alocações novas passaram de 8 e 197 para 3 e 3. O piloto compara a saída completa e conta uma verificação por arquivo. Entrega nomes na ordem inversa e recusa coluna ausente, coluna vazia excedente, digest divergente, rótulo incorreto e caminho relativo.
- AP6 usa raiz e subdiretório. Foram observadas duas chamadas a `try_clone` antes e zero depois. O controle recusa diretório ausente, tipo alterado e filho excedente.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.apex_cost.RowCost.$metodo"
```

A [contagem](../../../tests/reconstrucao/allocations.py) exclui realloc, preparação dos nomes observados e entradas reais de disco. As três alocações observadas correspondem ao cenário de uma raiz. Não são limite geral para várias pastas. Os adaptadores de arquivos e digest são sintéticos. A prova não mede latência, syscalls, SHA real, abertura integrada ou resistência a trocas no hospedeiro. A prova focal dispensa Cargo de produto. Os [checks de integração](tdd_rights_cost.md) incluem esse módulo. Sem novo modo, flag ou mudança de contrato para CLI e Settings. A reversão pode restaurar as leituras locais do lock e a representação anterior de `entries` sem migração dos artefatos.

Após a formatação e a emissão direta do caminho em writeln!, AP4, AP5 e AP6 passaram em 180132.xic7ODTQ, 180132.vGS0yu5X e 180133.CgljsolB.
