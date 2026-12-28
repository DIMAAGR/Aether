# Dependências do QuickCore e qualidade das evidências

[AET-241](../../../tasks/241-reconstrucao-core.md) · [34 arquivos](cruzamento.tsv) · Cruzamento independente dos 24 TSV de [AET-169](../../../tasks/evidencias/169/) com nove fontes Python e um manifesto de fontes Java. As conclusões abaixo dizem respeito às revisões de cada artefato. Nenhuma mudança em decisões, código, lista de permissões ou testes do projeto.

## Um consumidor ausente do grafo

A4 procura chamadas por expressão regular em [dependencias_a4.py](../../../tasks/evidencias/169/dependencias_a4.py#L34). O padrão exige continuidade entre LocalServices, o ponto e getService. Em [DevicePolicyManagerService.java, linhas 9274–9275](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/devicepolicy/java/com/android/server/devicepolicy/DevicePolicyManagerService.java#9274), Android 15 r1, o receptor termina uma linha e o ponto começa a seguinte. A instrução existe. A relação não aparece entre os dependentes de UriGrantsManagerService em A4 e nas tabelas derivadas.

No método sendBugreportToDeviceOwner, sob a trava de política, a fonte prepara o destino, o tipo e a autorização de leitura. Obtém UriGrantsManagerInternal, calcula as concessões necessárias no contexto do remetente e do usuário de destino, aplica as concessões e envia o broadcast. É um caminho condicional de administração. A fila de trabalho do Core precisa considerar o risco de reentrada ao adquirir serviço ou aguardar comunicação enquanto há uma trava do chamador. Não há medição de execução, latência ou contenção nessa leitura.

**Origem da discrepância.** Uma conferência de [operacoes_g10.py](../../../tasks/evidencias/169/operacoes_g10.py) pode ter sucesso com a aresta ausente. O conjunto esperado vem dos dependentes iniciados das ofertas, também derivadas de A4. O verificador testa chamadas declaradas e exige um nome de método, mas não compara o nome ao método que contém a chamada. A implementação de A4 também resolve colisões de nomes pelo primeiro arquivo encontrado. O caminho por prefixo inclui classes vizinhas e a expressão regular pode corresponder a comentários. São limites da extração estática.

### Contraprova independente

O analisador local isolado, JDK 25 com limite de heap 160 MiB, verificou por SHA-256 os 33 arquivos de [operacoes-g10.sha256](../../../tasks/evidencias/169/operacoes-g10.sha256) no diretório local de fontes r1. JavacTask.parse sem processadores de anotação e TreeScanner sobre MethodInvocationTree produziram zero diagnósticos. As referências de linha são dessas cópias. A consulta web à tag exata não retornou os arquivos. Nenhuma versão diferente foi usada para substituir os bytes fixados.

1. Reter chamadas de um argumento de getService, getServiceOrThrow, checkService, waitForService e getSystemService quando a expressão é Context.CONSTANTE ou um literal de classe. Registrar receptor, método envolvente e intervalo. Sem resolver tipos nem executar código.
2. Das 433 candidatas, 206 têm receptor LocalServices, 38 ServiceManager e 189 são consultas de contexto pela forma da chamada. As 59 linhas de consulta da tabela correspondem a uma chamada cada no método previsto, com argumento idêntico. São 43 locais, nove via ServiceManager e sete por contexto. As 43 relações de 21 proprietários fecham com as derivadas das ofertas.
3. Buscar outras chamadas que coincidam com símbolos publicados em A2 pelos candidatos G10. Três locais adicionais. Além da dependência de política descrita acima, [BinaryTransparencyService.java:1226](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/BinaryTransparencyService.java#1226) acessa o próprio serviço na thread de um trabalho agendado, categoria de autorreferência que A4 exclui. [Build.java:267](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/os/Build.java#267) consulta a política de identificadores dentro de getSerial, uma fachada fora das classes de serviço de A4. Não obter nem registrar o identificador.
4. O recorte de 33 arquivos foi selecionado para relações conhecidas. Nem mesmo esse conjunto menor se esgota ao conferir a tabela. Chamadas indiretas, Kotlin, JNI, argumentos dinâmicos, código inatingível, aliases e tipos homônimos requerem verificação própria. Não inferir ausência pelo complemento.

Para o planejamento, separar três chaves. A primeira identifica a ocorrência por revisão, arquivo, declarador e posição. A segunda identifica uma relação potencial entre operação consumidora e publicação. A terceira registra um despacho observado por geração, principal e resultado. Uma ocorrência pode apontar para vários candidatos. Propor controles novos com a mesma chamada em linhas diferentes, comentários, homônimos, classe aninhada e autorreferência. Para a política de URI, controles de identidade, destino, revogação e entrega somente após concessão válida. Nenhum desses controles foi executado.

## Cobertura cruzada

Foram lidas as 9.882 linhas de dados e 48.299 células das 24 tabelas, excluindo cabeçalhos e comentários. Campos uniformes dentro de cada arquivo, sem células vazias ou linhas de dados integralmente duplicadas. Traço, interrogação e zero permanecem distintos. Não há deduplicação automática entre tabelas.

| Conjunto | Fato conferido | Restrição de interpretação |
|---|---|---|
| Q1, A2, A3, A4 e A8 | Mesmo conjunto de 146 componentes. A2 reproduz os 13 campos de A4, operações e custo preliminar de Q1. Os 16 domínios A9 batem com A2. | Duas tabelas que copiam os mesmos dados não confirmam independentemente o comportamento. |
| Início | 82 identificados em B54 e B55, 54 adicionais em B55, um antes identificado sem confirmação em B55 e nove restantes. | Não identificado depende dos marcadores. Não assumir desativação real. |
| B2 | 171 linhas, incluindo mais 25 que A4. Dessas 25, 23 sob demanda, uma fachada e SettingsProvider em investigação. | Também permanecem em investigação PermissionPolicyService e ContentService. Separar publicação, armazenamento e observação. |
| A7 | 62 grupos e 1.109 arquivos, 4.485.213 bytes. Nove sinais de dois donos, dos quais três usam a chave recoverablekeystore.db. | Confirmar quem escreve, serializa, invalida e notifica por transação. Coincidência textual não garante conflito. |
| A6 | 141 nomes, dos quais 73 públicos, 35 ocultos e 33 SystemApi. Há 54 com ao menos uma marca positiva em nove APKs. | Referência no pacote não prova uso nem concessão. |
| G10 | 89 componentes sob demanda expõem 92 nomes candidatos, incluindo 14 pares conferidos em 13 publicadores. 69 nomes têm classe A4 e 23 estão fora da cobertura. | 87 nomes ofertados nas seis sessões. Os cinco restantes são textclassification, consumer_ir, hardware_properties, tethering e network_time_update_service. O contador de primeiro despacho do conjunto é zero. |
| Dependência interna | 22 dos 87 nomes ofertados pertencem a componentes com relações na tabela de operações. 46 possuem cobertura A4 sem essas relações e 19 estão fora de A4. | Ativação em resposta só a Binder não cobre consultas locais, inicialização por fase ou estado mantido sem app. |

O [ServiceManager do ramo Android 15](https://android.googlesource.com/platform/frameworks/base/%2B/refs/heads/android15-release/core/java/android/os/ServiceManager.java#147) consulta cache antes de recorrer ao gerenciador em getService e checkService. Mesmo uma busca válida pode não se converter em nova transação. A [ativação dinâmica AIDL](https://source.android.com/docs/core/architecture/aidl/dynamic-aidl) descreve serviços nativos controláveis por init e servicemanager. Não generalizar o mecanismo para todos os serviços Java de um único processo.

## Atribuição de uso no DEX

[consumidores_g10.py](../../../tasks/evidencias/169/consumidores_g10.py#L58) mapeia descritores de classes a um conjunto de responsabilidades. A inspeção espera nove APKs e 15 DEX, exige saída bem-sucedida do dump, recusa duplicatas e conserva um exemplo por grupo. O código normaliza o nome de F-Droid. Classes internas têm descritores próprios no resultado. Uma consulta adjacente requer registrador e PC compatíveis. Os [testes legados](../../../tasks/evidencias/169/consumidores_g10_test.py) cobrem parte dessas condições. Foram lidos sem execução.

Recalcular os totais por alvo a partir das duas tabelas de detalhe reproduz os 101 registros de cobertura. São 15 alvos com invoke, 42 sem uso direto encontrado e 44 sem classe A6. Oito APKs têm itens nas duas tabelas. A ausência de desk-clock nas linhas de detalhe não basta para afirmar que faltou seu DEX.

| Agregação | Grupos | Atribuições | Exemplos identificáveis | Exemplos com dois donos |
|---|---:|---:|---:|---:|
| Operações | 210 | 407 | 202 | 8 |
| Descobertas | 61 | 156 | 57 | 4 |

A chave de exemplo junta APK, DEX, deslocamento, PC, consumidor, evidência e linha. Todos os pares repetidos apontam para AuthService e BiometricService, coerente com o mapeamento de um descritor para mais de um candidato. Há grupos com mais de uma instrução e só o primeiro exemplo fica no TSV. Nem 407 nem o resultado de subtrair os oito exemplos é uma contagem verificada de sítios exclusivos. Preservar conjunto de destinatários potenciais até resolver o uso real.

## Custos e registros de ausência

[custos_a8.py](../../../tasks/evidencias/169/custos_a8.py#L39) soma repetições de cada bloco dentro da sessão, inclui zero onde falta a marca, calcula medianas por bloco e depois as soma por classe. Essa ordem difere da mediana das somas por classe indicada no comentário inicial. Duas operações alternantes são um controle importante para a futura suíte. As fases externas ficam à parte. Em seis sessões, 127 blocos têm uma atribuição e dois têm duas. São 2.607,5 ms exclusivos. StartActivityManager (287,5 ms) e InstallSystemProviders (201,5 ms) somam 489 ms distintos e aparecem como 978 ms na soma bruta da coluna compartilhada. O gerador já os reparte ao totalizar domínios. Contando cada bloco uma vez obtêm-se 3.096,5 ms em medianas, sem inferir duração fim a fim. StartPackageManagerService representa 1.329,5 ms dessa decomposição. Investigar seus consumidores antes de estimar trabalho evitável.

| Contagem por arquivo de uma sessão | Chamadas | Das quais oneway | Registros absent somados | system_server → servicemanager, código 2 |
|---|---:|---:|---:|---:|
| Captura G5 | 1.555 | 98 | 366 | 614 |
| Captura G9 | 1.556 | 94 | 366 | 614 |
| Descoberta G10 | 1.930 | 104 | 696 | 943 |
| Roteiro G10 | 1.906 | 259 | 470 | 740 |

A média repete o total em cada linha. As janelas e os consumidores diferem. Em descoberta, 313 dos 696 registros de ausência são de tethering. No roteiro são 118 de 470. Não somar a coluna de ausências às chamadas como se os eventos fossem disjuntos. [ausencias_g10.py](../../../tasks/evidencias/169/ausencias_g10.py) usa ocorrências de texto em outras seis sessões b55. Os marcadores repetidos não representam necessariamente incidentes independentes. Os códigos de saída dos lançamentos não substituem a inspeção fatal do ADR 084.

## Integridade da referência recuperada

[baseline.py](../../../tasks/evidencias/169/baseline.py) distingue cópia protegida de insumos vivos. Conferência independente, sem executar os binários, sem repor arquivos e sem alterar a cópia. O manifesto b55 declara Aether 0.6.4, build 55, macOS 27.0 arm64, Mac15,12, rustc 1.100.1 e javac 25. A tag local baseline/b55 aponta a 93032cec e os cabeçalhos a 8819ac34. A comparação de Git tem 23 arquivos Markdown e um TSV de responsabilidades, sem alteração de implementação. Não foi encontrada tag local separada baseline/b55-audit.

| Verificação de tamanho e SHA-256 | Cópia arquivada | Caminhos vivos |
|---|---:|---:|
| Objetos com digest no nome | 6.747 / 6.747 | 6.747 / 6.747 |
| Demais arquivos b55 | 615 / 615 | 450 / 615 |
| Binário b55-audit | 1 / 1 | 1 / 1 |

A cópia b55 tem 2.551.375.045 bytes. O binário de auditoria tem 6.106.960 bytes. Os itens com nome de digest foram efetivamente lidos. Os 163 caminhos ausentes e dois divergentes no ambiente ativo impedem tratá-lo como a mesma entrada. As nove estatísticas de mínimo, máximo, n e mediana do lançamento conferem, incluindo first_present mediano de 10.905,2 na série de seis. Essa amostra de referência histórica não estabelece o desempenho atual nem comprova compatibilidade.

### Rastro local

Em 28/12/2026, evidence-run com os analisadores privados em [diretório de investigação](README.md). cross.py 134707.hPf2Nj6a, deep169.py 134822.dfCMOhfZ após separar nome e digest, site169.py 134851.SRct9lM5, baseline169.py 134831.hXmB6w8b, archive169.py 135024.L3bqBf0Q e diferença entre revisões 135046.D7NVVmzC. A análise com JDK 25 usa `java -Xmx160m Lookups.java tasks/evidencias/169/operacoes-g10.sha256 target/g10-src-ViSf7O` indicando o caminho privado de Lookups.java. Saída original 135138.2GSj3db7 comparada por edge169.py em 135202.WiO9fuBC. O programa auxiliar não integra o build. Manter os arquivos de origem r1 fora da árvore de produto. Uma validação de governança versionada depende da fase de planejamento e do ciclo de TDD aprovado.
