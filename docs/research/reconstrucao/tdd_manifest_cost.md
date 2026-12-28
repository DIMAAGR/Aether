# AET-247 · custo de Manifest::installed

Base `e0801c84`. [Manifest::installed](../../../src/subsystems/environment/manifest.rs#L209) é o único método de produto alterado. O índice de revisões ainda não continha esse arquivo na consulta inicial. [Prova independente](../../../tests/reconstrucao/manifest_cost.py) executada em macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1, edição 2024.

## Fronteira de trabalho

As chamadas de instalação e atualização em `src/core/app/activity/visual/container.rs` 604 e 534 recebem o registro antes da publicação. Ambas descartam o primeiro elemento da resposta. O produtor continua retornando o manifesto lido e os bytes exatos. A releitura com `Self::parse` confirma que a próxima sessão aceitará o registro antes de publicar. Identidade, locks, arquivos, validação dos APKs, ativação, Settings e CLI permanecem sob os mesmos responsáveis.

- Linhas originais 215–239. A função de listas alocava um Vec de textos, fazia join e construía outro texto com delimitadores. A versão e a origem usavam null alocado antecipadamente inclusive com valores presentes. Agora `optional` empresta o literal null ou possui a saída do [codec compartilhado](../../../src/shared/codecs/json.rs#L208). O nome de versão e os campos de origem continuam passando pelo mesmo escape que os demais textos.
- Linhas originais 240–258. Capacidades numéricas, objetos de split e certificados clonados tinham vetores próprios. Sufixos eram concatenados antes do registro. Agora a função local `list` na linha 220 grava delimitadores, separadores e itens no próprio String do registro. O nome e o digest de cada split ainda são escapados individualmente. Não há suposição de que o chamador já tenha validado os campos.
- Linhas originais 259–273. A versão mínima continua 1.1 sem extensões, 1.2 com origem, 1.3 com linhagem e 1.4 com splits. Ordem, campos nulos, omissões e LF final permanecem. As duas passagens sobre a linhagem são deliberadas. O schema separa certificados de capacidades e exige correspondência posicional. O segundo percurso empresta os mesmos pares, sem armazenar uma lista intermediária.
- [Manifest::parse](../../../src/subsystems/environment/manifest.rs#L110) conserva o limite de 16 KiB, sintaxe JSON, schema, nome de pacote, caminho de base, digest e controle de campos desconhecidos. `Details::take` 295 valida tipos, intervalos, listas e vínculo entre capacidades e certificados. `splits` 385 confere quantidade, ordem, unicidade inclusive pela equivalência de caixa e digest. `ManifestInstallSource::parse` 415 verifica os pacotes, a faixa de origem e nomes extras. Nenhum desses leitores foi modificado.

## TDD focal

O piloto compila os corpos de produção do manifesto, JSON, validações de nomes e tipos de erro. A montagem seleciona os itens de keystore e omite os blocos de testes antigos. Python gera os bytes de referência com campos em ordem explícita, UTF-8, separadores compactos e LF interno como escape de quatro dígitos. A entrada Rust é obtida lendo esses bytes. Cada caso exige igualdade do registro completo e do manifesto retornado. Para negativos, o piloto modifica a estrutura antes da chamada a `installed`.

| ID e método em Cost | Red | Green | Refactor |
|---|---|---|---|
| R247-MAN1 test_optional_source | 183720.9UasY35t | 183746.9OvhAS7A | 183807.8oWP21OT |
| R247-MAN2 test_ordered_arrays | 183724.OzKzFZ6c | 183748.UtEbJJnl | 183809.58GHcSGQ |

Cada ID de evidência tem prefixo `run-20261228-`. Cada Red confirmou os bytes e as recusas, depois falhou pelo custo da primeira amostra, com status 101 no piloto e 1 no unittest. Cada Green e repetição após compartilhar o emissor de textos retornou 0 com um caso. A amostra com as três extensões juntas foi acrescentada na última passagem.

| Registro | Bytes | Leitura isolada | Escrita Red | Escrita Green | Escrita Refactor |
|---|---:|---:|---:|---:|---:|
| 1.1, listas vazias e versão ausente | 332 | 23 | 9 | 5 | 5 |
| 1.2, origem mista e versão com Unicode, aspas, barra invertida e LF | 479 | 36 | 17 | 8 | 8 |
| 1.3, dois signatários, dois certificados, duas ABIs e capacidades extremas | 657 | 37 | 30 | 11 | 11 |
| 1.4, um split sem linhagem | 441 | 33 | 15 | 7 | 7 |
| 1.4, origem, linhagem e dois splits | 990 | 66 | — | — | 17 |
| 1.4, linhagem e 64 splits | 6940 | 488 | 225 | 139 | 139 |

A unidade é chamada nova ao alocador Rust do [piloto](../../../tests/reconstrucao/allocations.py). A coluna de escrita é a diferença entre `installed` e uma leitura isolada dos mesmos bytes no mesmo processo. No maior caso, os totais passaram de 713 para 627. A expectativa de escrita é um String de registro e um por valor escapado. Crescimento por realloc, preparação dos dados, duração, memória de pico e I/O não estão nessa medida. Os casos recusam origem 6, registro acima do limite, splits invertidos, 65 splits e signatário inválido.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.manifest_cost.Cost.$metodo"
```

Sem Cargo de produto, teste legado ou validação integrada. A reversão local restaura o corpo anterior de `installed`. Como o contrato e os bytes permanecem estáveis, não há migração de recibos.
