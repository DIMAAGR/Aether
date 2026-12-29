# AET-247 · Seleção de atributos e declarações do launcher

Plano de [AND-696](plano_identidade_157a.md), revisão 33b766c6. Controle da projeção sem mudar semântica, API ou atributos de uma das variantes. Não alterar a variante local de launcher.rs na árvore ativa durante esta preparação.

## Onde há repetição

- IDP1. Em `package/launcher/eligibility.rs:42–67`, check_activity coleta uma lista de atributos e flags a cada chamada. check_asked reconhece cada entrada perguntada, clona o Attribute inteiro e repete sua classificação em check_attributes. Esse filtro só precisa da referência, da ordem e do ID canônico. check_attributes é também a variante estrita de serviço e provedor. Preservar o reconhecimento de atributos com ID pelo ID antes de qualquer nome, a exigência de namespace Android sem ID, o primeiro erro de atributo repetido ou recusado e o tratamento distinto de atributos desconhecidos.
- IDP2. Em `package/launcher.rs:180–318`, project já obtém a declaração única da classe solicitada para saber se é alias. Se não for, procura novamente na escolha explícita. Se for o alvo do alias de abertura, já a encontrou ainda antes. São os mesmos dados imutáveis dentro do pedido. Manter as chamadas de validação na ordem original, a escolha do índice do componente para os metadados, a exportação própria do alvo e o rótulo e ícone próprios do alias. Não alterar a recursão para outro alias nem as leituras de processo e configuração. O arquivo tem trabalho local nos dois extremos desse fluxo. O corte candidato exige transformação simétrica em cópias privadas de índice e checkout, verificação do patch e autorização do coordenador.

## Método de prova

Cada execução seleciona apenas um método em tests.reconstrucao.launcher_selection.LauncherSelection. O piloto usa a montagem de package_snapshots, as tabelas da própria árvore, find e Element da produção e rustc 2024 em diretório temporário.

- R247-IDP1 test_attributes. Instrumentar Clone no tipo Attribute sintético derivado do próprio AXML e contar chamadas ao classificador known. Três atributos suportados, incluindo flag e recurso, devem passar sem clonagem e com uma classificação cada. Exercitar separadamente desconhecido nas duas gramáticas, recusado, repetido, conflito nome/ID, namespace externo e permissão de alias.
- R247-IDP2 test_class_lookup. Contar entradas na busca unique. Executar o trecho real de project até a escolha de elemento, antes da leitura do ícone final. Observar índice, nome, alvo, ícone e texto de alias, exportação e elemento escolhido. Confirmar repasse a alias_info com índice e flags originais. O dublê não executa a projeção recursiva nem a serialização. Exigir precedência do erro do launcher no SDK 31 contra classe ausente, SDK 30 com filtro, alvo privado, duplicação e classe desabilitada.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest "tests.reconstrucao.launcher_selection.LauncherSelection.$metodo"
```


## Resultados

Recibos sob run-20261229-. As montagens iniciais 060443.SvP7Wzti e 060443.aCw0r2DZ falharam na localização do marcador de known e na visibilidade de class_name do dublê. Sem mudanças no produto, passei a localizar known na folha original e ajustei somente a visibilidade da cópia de class_name. Essas duas falhas não contam como Red.

| ID | Red | Green | Refactor |
|---|---|---|---|
| R247-IDP1 | 060453.tKppEcCy, 1, três clones e seis classificações | 060510.nLTPSOHb, 0 | 060518.FJUMn4Gf, 0 |
| R247-IDP2 | 060453.8Dq4bwr1, 1, buscas 3, 3, 4 e 4 | 060702.4traWnhk, 0 | 060709.v17oKJWC, 0 |

IDP1 usa validate para as duas gramáticas. O iterador composto tem apenas referências às listas. O clone do iterador reposiciona a leitura sem copiar valores do manifesto. Nenhum vetor intermediário das entradas selecionadas ou de regras combinadas é necessário. O vetor de IDs vistos continua detectando duplicatas na ordem original. A produção evita também inspecionar os atributos seguintes ao primeiro erro. A montagem de package_snapshots.app_types incluiu validate, sem mudança de oráculo. Na revisão final tornei explícito o atributo no par de FLAGS e simplifiquei a asserção do primeiro erro. Nos dois verdes foram zero cópias de Attribute e três chamadas de known no trecho medido. Não se trata de uma alegação de zero alocações.

IDP2 foi preparado em script privado para cópias independentes. A transformação armazena o índice da declaração direta já validada para o alvo do alias. A escolha explícita de outro componente consulta unique e usa o par devolvido para despachar o alias ou continuar a validação direta. O índice do launcher continua selecionando os seus próprios metadados na consulta padrão. A checagem antecipada da identidade do alvo impede que uma declaração alias seja tratada como destino direto. A consulta do alvo pelo seu nome conserva seu próprio exported mesmo quando o launcher é exportado. Nas cópias de índice e checkout o patch local original reaplicado sem tolerância de contexto na limpa transformada produziu os mesmos bytes da ativa transformada. Verificação exploratória, integração e recibo de publicação sob coordenação separada.

A coordenação aplicou IDP2 com plano 060601.e6sLkZc8, aplicação 060601.BF9d9ZT2 e verificação global 060602.yPFRb6vV. No Green e na revisão final a matriz mediu 2, 2, 3 e 2 buscas contra 3, 3, 4 e 4 no Red. A ordem é classe visível e classe privada quando o launcher é direto, depois as mesmas duas consultas quando o launcher é alias da privada. A revisão final confirmou também a seleção explícita do próprio launcher com uma busca quando direto ou duas quando alias, e a recusa de um alias que aponte para outro alias.

Sem validação integrada, execução de legado ou benchmark nesta unidade. A inversão da transformação deve preservar o patch de origem nas duas variantes. Os marcadores de project, check_alias e launcher_info e os testes em linha permanecem na raiz.
