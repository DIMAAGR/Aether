# AET-247 · Variantes de Package no índice e no checkout

Árvore 50dad60e em 29/12/2026. I designa o conteúdo do índice Git obtido com `git show :src/…`. L designa o checkout. A comparação foi somente de leitura. Os recibos privados run-20261229-023248.KrKMKnDH (I) e run-20261229-023218.FQboRuW1 (L) terminaram com código zero, stderr vazio. A correspondência foi conferida pelo caminho, método e linha de todas as pendências. Para os seis arquivos em src/subsystems/android/package são 76 linhas de método em I e 80 em L. Cada variante já registra 66 como kept. Restavam dez em I e catorze em L. As somas SHA-256 dos dois conjuntos conferem nos 16 primeiros dígitos com a [revisão das duas versões](revisao_package_snapshots.md), que também reúne as referências Android e os demais métodos. Aqui o objeto de comparação é o índice atual.

**Decisão de revisão** preservar os dez métodos do índice. Documentar as correspondências e os quatro acréscimos de L sem incorporar o checkout, validar sua política ou aprovar seu conteúdo. Nenhum teste executado, nenhuma edição de fonte ou de controle antigo. A contagem abaixo vem do inventário sintático. Cada tripla representa pontos de chamada, grupos repetidos e ocorrências nesses grupos. Ela não mede execuções, alocações nem latência.

| Arquivo e método | Linha I | I | Linha L | L |
| --- | ---: | --- | ---: | --- |
| app_service.rs · component_flags | — | — | 23 | 2/0/0 |
| receiver_info | 45 | 33/4/9 | 63 | 33/4/9 |
| service_info | 116 | 35/2/4 | 130 | 35/2/4 |
| launcher.rs · check_alias | 180 | 11/0/0 | 180 | 10/0/0 |
| project | 234 | 154/7/15 | 234 | 154/5/11 |
| embedding_certs | — | — | 518 | 20/1/2 |
| manifest.rs · own_themes | 384 | 16/0/0 | 386 | 1/0/0 |
| activity_references | — | — | 391 | 16/0/0 |
| needs_resources | 408 | 4/0/0 | 415 | 6/0/0 |
| resolve_components | 433 | 19/1/2 | 442 | 25/1/2 |
| microg.rs · is_play_store | 133 | 1/0/0 | 139 | 3/0/0 |
| resource_table.rs · complex_entries | 29 | 16/0/0 | 29 | 15/0/0 |
| strings | — | — | 50 | 23/2/4 |
| theme.rs · see_through | 62 | 28/1/4 | 62 | 28/1/4 |

## Componentes e precedência de erros

- **component_flags** só em L. Lê primeiro singleUser e depois visibleToInstantApps com ausência falsa. São dois atributos diferentes. O resultado combina 0x40000000 e 0x00100000. A declaração de um bit no parcel não implementa encaminhamento entre usuários. A mudança também amplia a lista de atributos admitidos.
- **receiver_info** seleciona a declaração, confere atributos e aplica habilitação, boot e flags antes de compor a resposta. I já representava a visibilidade, mas recusava singleUser. L desloca a leitura de visibilidade para depois da permissão. Se ambas tiverem tipos errados, a precedência pode mudar. Leituras booleanas de habilitação, boot e exportação têm chaves e defaults distintos. A extração de metadados continua condicionada à solicitação. Consumidores incluem app_components.rs:257 e authority.rs:497,573,872.
- **service_info** recusa inventário incompleto antes da procura. Em I o booleano de visibilidade é validado antes da filtragem e seu bit não integra a resposta. Em L a projeção ocorre depois de filtragem, label e permissão. Um serviço filtrado pode deixar de reportar o erro de tipo que I teria produzido. O bit de parada por tarefa continua separado. Chamadores em app_components.rs:265 e authority.rs:419,429,605,824. Distinguir a projeção de dados do uso posterior da informação em activity/authority/{services,jobs,neighbors}.rs. A igualdade das duas triplas por método não estabelece igualdade de comportamento.
- Controle futuro, se autorizado, cruzar serviço e receiver com boot aceito e recusado, componente desabilitado, flags individuais e combinadas, permissão inválida concorrente e visibilidade de tipo inesperado. Registrar ausência, erro e bits efetivamente serializados em separado.

## Escolha e projeção da atividade

- **check_alias** mantém a recusa do atributo de certificados no alias. A substituição do literal pela constante comum explica um ponto de chamada a menos. O parâmetro permission move a permissão entre listas aceitas e recusadas. project (274) e alias_info (553 em L) não consultam a mesma modalidade. As cópias das duas listas fixas e o acréscimo de uma chave são candidatos a uma representação emprestada, com controle da ordem de erro e duplicatas.
- **project** recebe launcher_info e activity_info (214, 229). O launcher, eventual destino e classe solicitada precisam ser comprovados com unicidade, habilitação, pacote, exportação e filtros corretos. Para classe solicitada diferente do launcher a chamada em 316 pode procurar o mesmo item de novo em 323 ou 362. A segunda ocorrência dentro da própria busca valida unicidade e não deve ser removida. Estudar retenção local do par índice e declaração entre ramos sob o mesmo empréstimo imutável, preservando a saída imediata de alias_info. Não antecipar essa busca para antes da validação do launcher. Metadados continuam vinculados ao índice selecionado. regime.rs:536, visual/binding_check.rs:22 e activity/authority.rs:2671 consultam launcher_info em contextos distintos.
- **embedding_certs** só em L. Para atividade direta, a recusa de I dá lugar à leitura de literal ou lista por ID. A ausência mantém lista presente vazia, declaração não resolvida ou lista vazia gera erro. A projeção converte em maiúsculas, ordena e deduplica. Cópia temporária do literal ou do vetor resolvido antes da conversão é evitável com uma fatia emprestada. Não aplicar esse tratamento a permissões nem inferir autorização de embedding. parcel_info.rs:1241,1281,1325–1333 distingue o conteúdo serializado. O teste adicionado localmente embedding_certs_are_what_the_app_declared (703) usa tabela já preenchida e não percorre o arquivo de recursos.
- Controle futuro, separar atividade direta, destino e alias com atributo próprio. Cruzar ausência, lista com repetições após normalização, literal vazio, recurso não resolvido, destino duplicado e consulta por classe avulsa. Conferir os bytes e a quantidade de buscas por classe.

## Da seleção de recursos à resposta

- **own_themes** faz a coleta em I e delega em L. **activity_references**, só em L, percorre atividades explícitas, aliases, launcher, destino do alias de launcher e aplicação. Seleciona a primeira referência correspondente por conjunto com resource_id, ordena e deduplica. A queda de 16 para um ponto em own_themes desloca o percurso para a função extraída. Não demonstra redução. Preservar a distinção entre ID de atributo e identificação textual.
- **needs_resources** interrompe na primeira referência de componente ou tema fora da plataforma. L acrescenta as referências de certificados. Ordenar e deduplicar vetores apenas para responder existência é um custo candidato a prova com iterador curto. É necessário manter a regra da primeira referência por conjunto. A inspeção em inspection/inventory.rs:31–35 testa presença da entrada antes de ler sob orçamento. inspection/file.rs:127–135 usa a leitura por descritor. Já unverified_manifest_for_providers (115–123) decide por referências de provider e não deve passar a abrir a tabela por causa de uma atividade.
- **resolve_components** recalcula os temas e retém os translúcidos. L também preenche a tabela de certificados por ID com os resultados disponíveis. Uma ausência nessa tabela reaparece como erro se a projeção pedir a referência. As outras substituições percorrem atributos mutáveis, exigem uma única configuração neutra e respeitam os tipos de habilitação, metadados e texto. Guardar resultados de um manifesto para outro confundiria a identidade do APK. Na consulta de providers, se já houve motivo para abrir a tabela, o mesmo resolvedor completo ainda roda.
- **complex_entries** conserva o contrato de mapa, cabeçalho, flags e limite calculado para entradas de doze bytes. I descarta o pool no retorno. L o devolve ao chamador, ligado ao empréstimo da tabela. A remoção do descarte explícito não demonstra economia de decodificação.
- **strings** só em L. Primeiro tenta lookup simples. Em erro descarta resultados parciais e tenta a leitura complexa, com possível segundo percurso da tabela. Exige uma só configuração neutra e valores textuais disponíveis no pool. A coleta complexa trata o mapa como lista de valores sem estabelecer por si só que o recurso é uma matriz textual. O diagnóstico anterior SNP3, registrado em revisao_package_snapshots.md, distingue esse ponto do limite externo do mapa. Não foi repetido aqui. A integração com a projeção ainda precisaria cobrir o tipo declarado, mapa de estilo, chave, pai, tamanho interno, múltiplas configurações e lista com item vazio.
- **see_through** escolhe a configuração compatível e prefere a última em empate. Em L ignora o pool retornado, em I recebe unidade. A procura por floating e translucent faz até duas passagens pelo mapa de cada variante elegível. Uma passagem poderia guardar a primeira ocorrência de cada chave. A herança deve preencher somente campos pendentes, preservar falso explícito, respeitar o limite de profundidade e a regra para temas da plataforma. Consumidores em manifest.rs:412,444 em L, incluindo consulta sem tabela para tema do sistema.

## Identificação de pacote

**is_play_store** exige o nome exato e compara a identidade informada sem distinguir caixa. I contém uma identidade. L considera uma segunda no mesmo predicado, mudança de política e não mera reorganização de chamadas. src/core/app/admission_check.rs:208–220 aplica a exceção de namespace na instalação com assinante único. O controle do perfil visual externo em 300–312 tem seu próprio contexto de decisão. A avaliação repetida pertence a fronteiras distintas. Não há confirmação independente da procedência adicional neste recorte. Qualquer incorporação depende de decisão do mantenedor, evidência de origem e controles separados para instalação, atualização e admissão visual. Nenhum dado de assinatura foi reproduzido.

Os controles acima são propostas pendentes. A classificação de revisão independe da aceitação de cada alteração local. Não houve cópia de fontes para o índice nem modificação das 18 mudanças locais.
