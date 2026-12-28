# Contratos Android e grão da comparação

[28 arquivos, 1.862 linhas](pares.tsv). Oito pares de coletas identificáveis pelo mesmo nome com o sufixo de plataforma trocado. O restante fixa controles ou traz uma só plataforma. Releitura histórica, sem execução nova. Não duplicar cobertura quando um extrato é idêntico à parte correspondente da coleta maior.

## Serviços e introspecção

A [AET-190](../../../tasks/190-servicos-pedidos-por-apps.md) registra 255 linhas na geração inicial e explicita a ampliação posterior. Nos dois arquivos presentes, separar pelo primeiro sinal de igualdade e validar unicidade do nome antes de comparar. Uma comparação posicional daria apenas sete linhas iguais. As cinco linhas adicionais mudam o alinhamento de todo o restante.

| População | Android | Aether | Mesmas chaves e valores |
|---|---:|---:|---:|
| Nomes enumerados | 142 | 147 | 93 |
| Demais chamadas | 131 | 131 | 108 |
| Subconjunto packages, já contado | 24 | 24 | 22 |

Das 142 buscas comuns, 72 devolvem objeto nos dois ambientes e 21 devolvem null nos dois. Dos 46 presentes apenas na referência, o Aether devolve null em 42, NullPointerException em duas, IllegalStateException em uma e UnsatisfiedLinkError em uma. As últimas quatro correspondem a media_router, vpn_management, permission_controller e performance_hint. Em sentido inverso, euicc e euicc_card aparecem no Aether com objeto e no Android com null. Em servicediscovery o Android registra RemoteException e o Aether null.

Os outros cinco identificadores são attention, content_capture, dream, power_exemption e test_network. Os três primeiros resultam em null, o quarto em objeto e o último em NullPointerException. A sonda em tests/fixtures/services-probe/src/org/example/services/ServicesProbe.java linhas 77–91 enumera campos String públicos de Context que terminam em _SERVICE, ordena seus valores e só então consulta cada nome. Todos os cinco constam com @hide e @TestApi em [Context.java r1](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/core/java/android/content/Context.java#L4883-L4890), linhas 4890, 5286, 5356, 5636 e 6352. A [documentação do Android](https://developer.android.com/guide/app-compatibility/restrictions-non-sdk-interfaces) descreve como restrições podem omitir membros de getFields. A causa precisa dependeria de confrontar as listas de API e o domínio do processo de cada ensaio. A enumeração sozinha não prova uma falha de autorização. Uma prova posterior deve separar visibilidade do campo, lookup pelo nome, publicação, identidade do objeto, autorização da chamada e efeito.

Nos 131 resultados de chamada, as 23 diferenças incluem tarefa, áudio, biometria, impressão digital, download, launcher, papel de navegador, vibração, papel de parede, widgets, Wi-Fi, toque, mídia, calendário, contatos, partida de componente ausente e os dois casos do pacote. Verificar também o tipo de recusa. Uma exceção de segurança removida pode significar perda de controle mesmo se a operação não produzir dados.

As 24 linhas packages de cada lado coincidem integralmente com os respectivos extratos de 191. Nos arquivos históricos os campos de certificado conferem até o último teste, a disponibilidade de getPublicKeys. A outra divergência é a declaração de touchscreen. As duas já são explícitas na [AET-191](../../../tasks/191-informacoes-do-proprio-pacote.md). Não tratar a chave ausente como divergência do certificado nem usar o hash curto como prova nova do signatário.

## Armazenamento, serviços entre processos e telas

- [AET-188](../../../tasks/188-armazenamento-compartilhado.md). São 92 de 103 linhas iguais com gestão de armazenamento e 71 de 103 sem ela. As onze diferenças no primeiro modo persistem no segundo. O segundo acrescenta 21 posições, inclusive criação e manipulação em Download e respostas de mídia. A falha inicial de criação impede isolar todas as operações seguintes. O arquivo FileObserver vem apenas da referência. Preservar a ordem por descritor, máscara e cookie em renomeação, substituição e remoção com arquivo aberto.
- Em 192, as 25 linhas são idênticas, incluindo a ordem de new intent e os conjuntos de instâncias removidas. O último registro é end. Essa igualdade não se estende aos outros cenários de tarefa.
- Em 200, processes-probe conserva os 20 eventos com multiplicidade. Há três trocas de vizinhos nas posições 8–9, 13–14 e 18–19. No segundo ciclo a ordem relativa de criação e bind merece verificação por PID e sequência no emissor. Não descartar diferenças de ordem apenas porque a lista ordenada coincide.
- No caller, 50 posições de 62 e 61 registros por multiplicidade coincidem. A consulta ao provedor privado devolve null onde a referência lança SecurityException. Isso também ocorre no sibling, cujo Android termina com apenas 22 linhas ante 71 do Aether. Não aprovar nem reprovar as 49 excedentes por comparação sem par. As coletas de pacote separam chamador com comparação −3 e irmão com comparação zero. Na coleta com dois consumidores, separar as gerações antes de comparar criação e descarte.
- Screens em 209 contém resultado do crash e end. Em 210 com bloqueio, a conta é cancelada e o registro acaba em ask.crash. Choice 209 e 210 têm 91 linhas cada e diferem em seis, todas em pick. Dois fatores mudam, build e bloqueio. O controle de 204 não tem o mesmo roteiro do de 205. O registro do login sem WebView traz falha fatal na principal, depois do passo 4 de 8. Não confundir com a exibição de [formulários em outra geração](capturas.md).

Evidências locais de 28/12/2026. Comparação 150958.AJwhM6OU, fonte de Context 151339.RCD2sevK e inventário 151534.3jP3Ldkh. Para reproduzir, comparar registros pelo nome apenas nas seções de chave única. Usar posição e multiconjunto separadamente nos callbacks, conservar sufixos e tentativas completas e não retirar erros.
