# AET-244 · CAT11, vínculo de operação

Planejamento anterior ao Red em fe76cecc, após [triagem](triagem_cat11.md). O parecer por corpo do CAT7 não diferencia dois intervalos no mesmo método. Criar uma leitura complementar por chamada com esquema independente que consome exclusivamente o objeto recém-validado por site_catalog.inspect. Não editar scanner, relatório manual ou reclassificar corpos. Em particular a nova verificação não poderá converter pendência CAT7 ou lacuna CAT8 em aceite.

* binding. Duas regiões e um ponto em um corpo, variantes com posições iguais e provas externas sintéticas. Uma operação declarada deixa as outras pendentes. Atribuir ocorrência ao ponto e duração à região. Recusar dupla atribuição, coluna, nome, contexto, dono, feature ou revisão divergentes e colisão da chave sem coluna.
* witness. Ligar o registro integral de escopo e frequências à prova de revisão. Recusar reuso após troca de operação ou volume, prova inexistente, derivada de outra variante, alterada, link ou saída fora do diretório.
* dependencies. Indireção deve partir de um observador de duração, chegar ao corpo exato e identificar limite e entradas alternativas. Rejeitar destino órfão, escopo vazio, ciclo, dupla declaração e uso de ponto para cobrir dependência. Preservar parcial e toda pendência anterior. Não somar a mesma região como múltiplas durações.

## Entrega independente

tools/architecture/site_operations.py expõe inspect(report, path). report deve ser o retorno em memória de site_catalog.inspect da coleta presente, no mesmo checkout íntegro, nunca um JSON de proveniência desconhecida. path é o arquivo de revisão externo de uma variante ou None para inventariar sem declarar associações. Não há efeito em --sites, --calls ou na governança nesta etapa. O verificador não gera decisões nem escreve arquivos.

Para emitir a fila inicial, manter o relatório manual do CAT7–8 e chamar o complemento sem revisão. unassigned preserva as localizações ainda disponíveis. A contagem pending é de chamadas, parent_pending de corpos e gaps de lacunas. elapsed e occurrences contam vínculos estáticos revistos, nunca amostras de tempo ou eventos realmente recebidos. Um mesmo arquivo físico ou rótulo pode participar de alvos ou escopos distintos. Evitar somar intervalos que contenham trabalho comum.

### Fluxo de revisão manual

1. Escolher a variante do relatório, identificar a operação com a equipe responsável e revisar o chamador, escopo lexical, autorização, consumidor e semântica de retorno. Separar o ponto de uma duração e a medição de bytes de inferências de alocação. Conferir em qual thread e processo há destino ativo. Se não houver prova, manter a posição pendente.
2. Em diretório privado estável, fora da árvore, preparar JSON com version inteiro 1, target, features, receipt e sources exatamente iguais ao catálogo, mais operations. A ordem de features é canônica. Cada item contém call e witness. Cada call identifica file, origin, owner, place, method, label, measure e context da fonte. file é relativo à raiz e origin é a posição inicial do dono. place é a localização da chamada, com linha e coluna. Associar operation, metric, scope, frequency, volume e dependencies. O ID semântico operation pode agrupar posições revisadas da mesma métrica. Cada posição física só aparece uma vez. Uma colisão de arquivo, linha e nome no transporte impede atribuição mesmo que só uma das entradas tenha sido revisada. O identificador de família isolado não é um vínculo.
3. Usar metric occurrence para point e elapsed para span. Para cada dependência indireta registrar file, origin e owner do dependente dentro da mesma variante, scope do trabalho delegado, alternatives descrevendo outras entradas e coverage bounded ou partial. bounded descreve apenas a invocação delimitada, nunca a totalidade do chamado. partial deixa a cobertura incompleta. Duas chamadas físicas podem observar invocações distintas do mesmo filho. O mesmo observador não pode declarar duas vezes o mesmo dependente. Uma ocorrência instantânea não pode observar duração de dependência. O grafo é de atribuição entre corpos, não o grafo de chamadas. A recursão do produto não autoriza uma cadeia circular de provas. Se não houver limite independente demonstrado, não declarar essa aresta.
4. Criar witness, nome simples de documento JSON irmão com version inteiro 1, control do caso, finding que descreva a constatação, artifact com o nome simples da prova bruta irmã, sha256 integral dessa prova não vazia e binding. O valor binding é o SHA-256 hexadecimal dos bytes produzidos por json.dumps(dict(version=1, **variant, call=call), sort_keys=True, separators=(",", ":")).encode(), onde variant contém somente target, features, receipt e sources. Reutilizar a mesma prova bruta em posições diferentes exige documentos de vínculo distintos. Alterações em frequência, métrica, volume, região ou arestas exigem revalidação. Não guardar dados pessoais, argumentos privados ou credenciais nesses documentos.
5. Conferir cada ligação pelo complemento. Prova ausente, alterada, link simbólico, apontando para a própria decisão, caminho ascendente, ciclo, duplicidade ou declaração obsoleta são erros. Os hashes verificam igualdade e associação, não assinatura de autoria, qualidade do achado ou suficiência do exercício. A validação pressupõe pasta estável durante a leitura. Arquivos de prova compartilhados são lidos em fluxo uma vez por chamada de inspect. O índice de sites e o grafo ocupam memória proporcional às entradas e ligações. O custo é offline.

A palavra complete mantém o veto de report["complete"] e requer zero sites pendentes e zero arestas parciais. Um observador nunca conclui uma decisão CAT7 de outro corpo. A revisão de CAT7 e a desta camada são complementares. O documento de CAT7 contém o parecer sobre o corpo e não é incorporado ao hash do observador. Para entrega integral preservar os dois documentos e as provas sob um manifesto de evidência comum. Um documento operacional sem uma decisão CAT7 válida não promove esse corpo.

### Integração proposta depois da publicação

Introduzir no coletor entrada opcional por (target, tuple(features)), de origem externa, sem derivar o caminho do arquivo do rótulo do evento. Validar índice e nomes simples, rejeitar duplicatas e variantes residuais. Para cada scan válido usar o objeto do passo CAT7 antes da serialização. Se não houver documento, passar None. Registrar resultado de operação e erro separadamente no diretório de evidência, sem apagar stdout, stderr ou parecer de corpos. Em modo de fila, manter ausência como pendência. Em aceite estrito exigir a conjunção de integridade, CAT7–8 e CAT11 em cada variante. Erros de revisão jamais impedem a emissão das variantes independentes. A integração requer novos controles de ausência de gerador, revisão faltante em apenas um alvo, diferença entre fila e aceite, erro parcial, prova de outra variante, deriva de fontes e separação de perfis com e sem telemetry. Nenhum arquivo da governança foi alterado neste recorte.

## TDD focal

29/12/2026, macOS 27.0 arm64, Python 3.11.6, dados sintéticos em TemporaryDirectory privado. Duas funções, chamadas timed, timed_bytes e mark, controle de filho e quatro posições físicas. Cada seletor é tests.reconstrucao.site_operations.Operations. seguido do método, um de cada vez. Prefixo de evidência run-20261229-.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "$seletor"
```

| ID | Método | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| R244-OP1 | test_binding | 062150.BkhKdGJU e 062201.YKCULr7i | 062235.WdsFTtIx | 062322.X5oX2D55 |
| R244-OP2 | test_witness | 062150.6VvmvnUa | 062235.Dgopf7V0 | 062322.Nljdm4md |
| R244-OP3 | test_dependencies | 062151.AcjHxUZH | 062235.cPQH3zJl | 062323.j5n8p582 |

Os Reds retornaram 1 por contagem vazia de pendências, aceitação indevida de prova divergente e ausência de ligação de filho. O segundo Red de OP1 inclui o modo sem documento e o controle de completude com CAT7 sintético válido. Cada execução posterior retornou 0 com um único teste. O Refactor isolou a indexação de todas as posições antes do consumo da primeira decisão e usou hashlib.file_digest para a prova. A leitura não promove regiões desconhecidas a decisões. Sem execução de convidados, recompilação Cargo ou provas históricas.

## Origem efetiva e deriva

A tentativa 062245.M1L6385f com os recibos anteriores 060930.WnI2mQ9b e 060934.mnIt37Jg parou no primeiro catálogo por divergência de tamanho. A árvore ativa já trazia novos bytes em src/shared/codecs/json.rs, src/subsystems/android/package/gapps/render.rs e src/subsystems/environment/manifest.rs. Não trocar a fonte de decisão nem relaxar o digest. Reemitidos os dois recibos com o binário já construído, na raiz do projeto, um por vez, com raiz igual a lib e depois bin.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 tools/architecture/target/debug/architecture --sites "$raiz" keystore telemetry
```

062332.6RlYSG1Y e 062336.NeunbkES, saída 0. Em 062336.QLSMgk9l a leitura verificou por site_catalog.snapshot o estado antes e depois da interpretação, passou ambos os .stdout por site_catalog.inspect e depois site_operations.inspect(report, None). Saída 0 com 6075 e 239 corpos pendentes, 136 e 67 lacunas, 38 e 12 chamadas pendentes, zero duração ou ocorrência revista e complete falso nos dois alvos. O snapshot cobre a releitura, sem provar imutabilidade entre emissão e releitura. No multiconjunto de nomes saíram render::list e Manifest::installed::list e entrou shared::codecs::json::write_array. O saldo passou de 6315 para 6314 corpos, sem mudança nas 50 linhas de site-call. Os 203 registros de incerteza continuam separados. A mesma contagem de locais não permite reutilizar documentos vinculados a fontes antigas. O exercício no binário final, atribuição entre processos, relógios, perdas e custo seguem pendentes.
