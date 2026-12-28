# AET-169 · Entregas por capacidade a partir do M06

21/12/2026 · [Roadmap](roadmap.md) · [Quadro](../../tasks/README.md) · [Coortes](coortes-pos-m06.md) · [Continuidade](../research/continuidade-pos-m06.md)

A [AET-169](../../tasks/169-quickcore-autoridade.md) preserva o inventário, as decisões, a história de implementação e o aceite integrado do QuickCore. Os novos itens identificam entregas observáveis por consumidor. Um contrato implementado pode servir a várias coortes. A primeira tarefa responsável guarda a evidência, as seguintes citam a prova anterior e acrescentam somente o comportamento novo ou a regressão necessária.

A referência de partida é `e07ff0d6`, build 98, etapa C. Permanecem abertas vinte caixas na AET-169, incluindo grupos e subtarefas aninhadas. A divisão não soma essas caixas aos cinquenta novos itens para calcular progresso. A entrada em uma coorte indica uma meta de prova. Não promove a classificação de um aplicativo, não fecha um marco nem migra automaticamente uma responsabilidade.

## Contratos e sucessoras

| Marco | Tarefa que recebe a entrega | Origem na AET-169 | Casos da [matriz](../../tasks/evidencias/169/matriz-validacao-d.md) |
| --- | --- | --- | --- |
| M07 | [AET-172 · Navegação local e ciclo da sessão](../../tasks/172-navegacao-local.md) | G2, G9.8, G11.18, G12.4–5 | K2, K3, K5–7, K10 |
| M08 | [AET-173 · Reprodução e foco de áudio](../../tasks/173-reproducao-audio.md) | G10.2 audio, G10.3, G11.10, G12 | K1, K4, K5, K8, K9 |
| M09 | [AET-174 · Provedores de documentos e concessões de URI](../../tasks/174-documentos-grants.md) | G7.5, G8, G10.3, G12 | K1, K2, K4, K8, K9 |
| M10 | [AET-175 · Edição local e área de transferência](../../tasks/175-edicao-local.md) | G8, G9, G10.2 clipboard, font, search e uimode, G10.3 | K2–4, K6–9 |
| M11 | [AET-176 · Rede e operações de catálogo](../../tasks/176-catalogos-rede.md) | G6, G7, G10.3, G11, G12 | K2, K4, K5, K8–10 |
| M12 | [AET-177 · Gráficos e apresentação de vídeo](../../tasks/177-graficos-video.md) | G9.9, G10.2 power, G10.3, G12.5 | K3, K4, K7–10 |
| M13 | [AET-178 · Permissões de captura e sensores](../../tasks/178-captura-sensores.md) | G7.5–6, G10.2 serial, G10.3, G11, G12 | K2–5, K8, K9 |
| M14 | [AET-179 · Localização e sessões de mapas](../../tasks/179-localizacao-mapas.md) | G7.5–6, G10.2 location, G10.3, G12 | K2, K4, K7–9 |
| M15 | [AET-180 · Trabalho em segundo plano e notificações](../../tasks/180-segundo-plano.md) | G9.8, G10.2 notification, power, dropbox, slice e usagestats, G10.3, G11 | K2–5, K8–10 |
| M16 | [AET-181 · Integração web e validação entre regimes](../../tasks/181-web-integracao.md) | G2, G10.2–3, G11, G12 e D–G | L1 e K1–10 |

Cada nova tarefa reaproveita G1, G3–6 e G8 para instrumentação, transporte, identidade e configurações conforme seu contrato. G7.5 começa nas concessões de documentos e reaparece em captura e localização. G7.6 exige decisão explícita antes do primeiro acesso protegido, mesmo se surgir em um aplicativo de um marco anterior. Uma tarefa que não precisa dessa capacidade continua independente. G9.8 ainda exige observar o encerramento em D, mesmo com as provas dirigidas já existentes.

## Responsabilidades transversais

| Item aberto | Onde registrar a prova | Condição verificável |
| --- | --- | --- |
| A0 e A8 | [AET-169](../../tasks/169-quickcore-autoridade.md) com [AET-043](../../tasks/043-bench-sessao.md), [AET-132](../../tasks/132-caminho-run.md), [AET-137](../../tasks/137-gestos.md) e [AET-146](../../tasks/146-escala.md) | Preservar build 55. Identificar a lacuna da medida de cliques, reconciliar os eventos Binder e atribuir CPU, memória, threads e despertares por operação. Uma execução nova de outro build não substitui a linha de base ausente. |
| C1, G10 e G10.2 | A tarefa do primeiro consumidor observado | As doze fachadas estão distribuídas entre áudio, edição, gráficos, captura, localização e segundo plano. Registrar a primeira chamada, o dono, a resposta observável e a retirada. Aviso de texto não comprova notificações completas. |
| G10.3 | [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md), [AET-168](../../tasks/168-auditoria-servicos-system-server.md) e tarefa consumidora | Reconciliar as 89 responsabilidades B2 com [ofertas](../../tasks/evidencias/169/ofertas-g10.md), [operações](../../tasks/evidencias/169/operacoes-g10.md) e [consumidores](../../tasks/evidencias/169/consumidores-g10.md). Preservar a diferença entre nome, operação e responsabilidade. Uma referência estática não requisita inicialização. |
| C2, G2 e G11 | [AET-169](../../tasks/169-quickcore-autoridade.md) com [AET-140](../../tasks/140-servicos.md), [AET-156](../../tasks/156-binder-jni-canonico.md) e [AET-168](../../tasks/168-auditoria-servicos-system-server.md) | Exercitar a seleção explícita e verificar o PID da autoridade em cada operação transferida do [Híbrido](../../tasks/evidencias/169/hibrido-g11.md). Revalidar abertura, callbacks, reconexão e encerramento da referência gerenciada. Impedir dois donos ativos. |
| C4, G9 e G12 | Cada sucessora no lote correspondente | Conferir compilação, Clippy, unitários e composição efetiva. Reutilizar [vínculo](../../tasks/evidencias/169/vinculo-g12.md) e [janelas](../../tasks/evidencias/169/janelas-g12.md). Demonstrar o fluxo real sem SystemServer no QuickCore. Cobrir o mesmo caso em referência e Híbrido separadamente. |
| D, E, F e G | [AET-169](../../tasks/169-quickcore-autoridade.md) mantém o aceite integrado | Reunir a matriz de cada lote, agrupar falhas pela causa, repetir afetados e dependentes, depois consolidar diferencial, regressão, M00 e desempenho conforme as autorizações aplicáveis. AET-181 entrega a conferência entre regimes. Não aprovar a migração enquanto faltarem destinos, provas ou controles. |

O [ADR 085](../decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado) orienta todos os recortes. Usar o dono existente, abrir o recurso no primeiro consumo elegível e retirá-lo com o último. Registrar indisponibilidade legítima conforme o Android de referência. Manter uma lacuna funcional como bloqueio se o consumidor exige o recurso. Uma regressão interrompe a transferência daquela operação. A reversão fica explícita no regime de teste, sem fallback silencioso em produção.

## Rastreabilidade das frentes anteriores

O [quadro](../../tasks/README.md) e [MARCOS](../../MARCOS.md) atribuem cada tarefa a um marco. Esta tabela identifica reutilização técnica e mantém os nomes antigos apenas para localizar registros históricos. Os estados originais, inclusive hipóteses descartadas, ficam nas tarefas existentes.

| Frente de origem | IDs preservados | Integração com as novas entregas |
| --- | --- | --- |
| Sessão, abertura e medida | 043, 116, 132–137, 147, 148, 150, 151, 166 | Reutilizar a correlação de gestos da 133 e o supervisor da 148 a partir da 172. A 151 foi encerrada sem ganho. Novas otimizações exigem hipótese e comparação próprias. |
| Segurança e instalação | 062, 073, 138, 139, 149, 171 | Começar pela 172. Isolar a admissão, a integridade da atualização e a autorização para executar. Reaplicar aos documentos da 174 e ao catálogo da 176. |
| Serviços e arquitetura | 125, 130, 140, 141, 144, 156, 157, 168, 169 | Consultar consumo por operação antes de mover serviços. Conferir isolamento de dados e unicidade JNI em todos os regimes. A revisão de arquitetura acompanha as entregas. |
| Janela, entrada e pressão de recursos | 119, 142, 143, 145, 146, 152, 155, 170 | Verificar geometria e foco na 172, edição na 175 e vídeo na 177. Preservar as decisões de pausa da 152 e de autorização da 155 até revisão explícita. |
| Áudio, aplicativos nativos e catálogo | 118, 153, 154 | A 173 consome a investigação de mídia. O catálogo e a matriz de estabilidade acompanham todas as coortes e guardam resultados por versão. |
| Antigo M07 · Flutter | 050 | Manter a prova do APK próprio em release separada dos aplicativos reais, com JNI, Activity e apresentação comprovados. Usar o contrato gráfico da 177 quando pertinente. |
| Antigo M08 · Aplicativos reais | 045, 062, 070 | Ampliar fixtures, admitir o pacote e provar o fluxo real como três resultados independentes em cada coorte. |
| Antigo M09 · Gestão | 072–080, 082, 083 | A CLI continua sendo a entrada. Containers, atualização, modos, associação e launcher reutilizam a admissão da 172 e a autorização de dados da 174. Não exigir interfaces gráficas para instalar. |
| Antigo M10 · Desenvolvimento | 046–049, 051, 054, 084–089 | Preservar diagnóstico, operação headless, isolamento e autorização por sessão. ADB, ferramentas Flutter, IDE, CI e medições têm provas próprias. Desempenho do runtime não comprova hot reload. |
| Administração e divulgação | 147, 160–167 | Compartilhar contratos de instalação, sessões, inspeção e benchmark entre CLI, TUI e Studio. Publicar no site somente classificações reproduzíveis e resultados acompanhados de versão, regime e limitações. |

## Critérios comuns

1. Fixar pacote, origem, versão, digest, build, arquitetura, perfil de tela, ambiente, dados de teste e regime. Diferenciar APK candidato, instalado, iniciado, fluxo concluído, equivalência diferencial e aceite de catálogo. Se a admissão falhar, registrar a primeira causa e bloquear somente dependentes.
2. Registrar o consumidor, a operação Android, ABI ou transação, chamada de retorno, identidade, dono, duração, controle negativo, reversão e vínculo à evidência. Fixar o resultado esperado antes da coleta. Manter dados pessoais fora dos testes.
3. Implementar com testes locais e preparar a matriz do lote antes da bateria funcional. Ao corrigir uma falha, repetir o caso e os dependentes e conservar os casos anteriores na regressão acumulada. Preservar as saídas originais, fechar o lote antes das correções e respeitar os ADRs 075 e 084. Falha fatal reprova um caso positivo mesmo com saída zero.
4. Para otimização, declarar hipótese e métrica antes de comparar. Usar as mesmas entradas, energia e pressão de memória registradas, ordem intercalada e nenhuma preparação artificial. Para abertura, separar primeiro conteúdo apresentado pelo Metal de encerramento. Reportar amostras, falhas, mediana, p95 e dispersão. Não atribuir ganho a uma amostra inválida.
5. Publicar por marco quantos candidatos tiveram cada fluxo testado, quantos passaram, quantos falharam e quantos ficaram bloqueados ou não executados. Separar o conjunto novo da regressão das coortes anteriores. Não contar a mesma evidência duas vezes no aceite.

## Distribuição da infraestrutura

O [ADR 092](../decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) incorpora as 22 tarefas do antigo Pós-M06 aos marcos numerados. Cada linha indica onde cobrar o aceite final. A implementação, as medições e os controles necessários ao consumidor começam no primeiro uso. Uma dependência de uma tarefa cujo aceite global vem depois exige a prova do contrato usado agora. Falta de autorização, isolamento ou integridade bloqueia a operação. Registrar a prova na tarefa proprietária e citar o resultado nas coortes seguintes.

| Marco | AET incorporadas | Resultado a verificar com a coorte |
| --- | --- | --- |
| M07 | 043, 133, 135, 148, 149, 171 | Da instalação à janela, medir criação e retomada, conferir identidade, confinamento, encerramento e reabertura após reiniciar o Mac. Preservar a correlação do Counter já concluída. |
| M08 | 140 | Ativar os serviços necessários à reprodução, recuperar foco e retirar recursos ao parar. |
| M09 | 138, 139 | Proteger documentos, persistir escritas e revogar mapeamentos e chaves após falha. |
| M10 | 132, 134 | Abrir e retomar o editor pela CLI sem depender do laboratório ou de prontidão global. |
| M11 | 150, 151 | Medir o custo da camada Linux e do ART ao abrir catálogos. Manter encerrada a hipótese de leitura antecipada sem ganho. |
| M12 | 119, 170 | Validar janelas, escala e configuração por sessão nos fluxos gráficos e Flutter. |
| M13 | 156 | Preservar propriedade única do JNI ao usar câmera e sensores. |
| M14 | 157 | Revisar fronteiras de responsabilidade, aquisição e liberação durante navegação e localização. |
| M15 | 125, 168 | Verificar serviços sob demanda, autoridade por operação, retomada e retirada em segundo plano. |
| M16 | 116, 130, 169 | Consolidar medições e controles acumulados e demonstrar equivalência nos três regimes. |

As AET-172 a 181 entregam as operações do QuickCore em sequência desde M07. AET-169 mantém o trabalho em andamento da etapa C e reúne a validação integrada no M16. AET-043 mede desde M07 e AET-116 acompanha os resultados de cada marco. Essa redistribuição preserva os critérios, o histórico das duas tarefas encerradas e as referências das issues.

## Preservação proposta na AET-241

A [matriz O01–O22](../research/reconstrucao/matriz.md) relaciona admissão, efeitos, custo e regressão por operação às entregas acima. A campanha na branch M07.5 mantém os titulares M07–M16, os casos K e L e as barreiras de SystemServer e Hybrid. Nenhuma linha futura conta como evidência de capacidade.
