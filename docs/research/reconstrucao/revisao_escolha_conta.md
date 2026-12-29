# AET-249 · Escolha, criação de conta e consentimento

Revisão estática de `96be9ceb` com [BND4](tdd_bundle.md) aplicado. Referências relativas a `src/subsystems/android`. Lidos os três módulos de `activity/authority/accounts/`. As chamadas do serviço da autoridade, a espera da janela e as respostas de outra sessão são momentos distintos. O Binder mantém identidade de sessão e posições de objetos. A janela recebe rótulos e devolve a decisão. A autorização e a alteração persistida pertencem à autoridade e às fachadas. Não houve execução nem acesso a contas reais.

## Entradas, destino e responsabilidade

- `intent.rs:95–116,422–474` lê a ação e a URI admitida com limite de 4095 bytes, depois campos, PrivateExtras e marcador final. A escrita com objetos reemite posições permitidas na nova base. A simples existência de bytes parecidos com um Binder não cria posição listada.
- `activity/authority/handoff.rs:1167–1182,280–301` distingue a tela de escolha por componente e a de consentimento por componente e ID vivo. NEW_TASK cancela o resultado do solicitante antes de continuar sem request. Não fundir essa comunicação com o resultado posterior do autenticador.
- `activity/authority/grants.rs:137–238,286–365` mantém pedidos e a janela em curso. Uma única oferta Add é tomada sem lista. Sem ações, lista vazia, fila cheia ou impossibilidade de exibir, o fluxo recusa. A posição selecionada indexa as ofertas do próprio pedido. A cópia da oferta de adição permite manter a lista de retorno se a criação for cancelada. Um pedido com resposta Binder e um pedido de Activity têm destinos e tempos de vida diferentes.
- `activity/authority/accounts.rs:497–588,694–712,875–945,1099–1152` valida interface e handle, identifica o solicitante, confere pacote para GET_AUTH_TOKEN, mantém a resposta, aplica regras de gerenciamento e tokens próprios, e encaminha ao autenticador local ou vizinho. A sessão que possui o autenticador volta a conferir concessão antes de divulgar token. Não transportar uma decisão do processo solicitante como prova suficiente para outro processo.
- `activity/authority.rs:2089–2097` entrega a morte primeiro a service_binder_died, que retira a entrada de held inteira (`authority/services.rs:1037–1048`). Só depois account_asker_died elimina consentimentos, escolhas e sessões. hold registra uma vigilância por handle e soma ocorrências. release reduz contagem e só desfaz a vigilância ao chegar a zero, ou retorna sem efeitos se a entrada já caiu (182–219). Não inferir vazamento pelo simples fato de drop_choices não fazer novo forget.

## choice.rs

| Linhas e método | Decisão por chamada |
|---|---|
| 45–52 account | Preservar classe exata, leitura de nome antes do tipo e retorno interno (tipo, nome). A função não exige fim da fatia. A escrita de Account inclui campo adicional. Trocar por chave de texto simples ou exigir fim alteraria a entrada admitida. |
| 55–84 Accepts::read | Manter BND4. Uma análise de spans, filtro aplicado aos valores presentes e abertura posterior das opções. Contas e tipos incorretos devem falhar em vez de tornar o filtro amplo. O agrupamento da tela seguinte não autoriza removê-los. |
| 86–89 is_screen | Manter comparação do par completo. Não decide visibilidade. |
| 91–98 label | Preservar saneamento por line em cada campo e o texto de adição. Gerar só quando a janela vai perguntar. Não usar rótulo como chave, pois dois valores podem ser abreviados da mesma forma. |
| 100–108 chosen | Candidato de cópia. Clona nome e tipo em Extra::Text antes de serializar. A saída precisa pertencer à mensagem. Uma API de escrita emprestada só compensa com ganho demonstrado em outros produtores, sem duplicar ordenação Java. |
| 113–162 account_choices | Candidato principal. Descobre autenticadores antes do filtro. Clona o pacote e os nomes de tipos antes de descartar tipos, depois clona os pares em known.iter().cloned(). É possível filtrar por referência, emprestar o pacote e iterar por referência antes de mover os nomes aceitos para Add. Preservar ordem, prioridade estável da seleção, limite de 64 contas e mais 64 tipos de adição, inclusive tipos sem contas mostradas. Não encerrar na 64ª ocorrência antes de aplicar seleção e filtros. |
| 165–178 account_chosen | Preservar show_account após decisão do usuário. Reconsulta o registro no estado então vigente. authenticator clona Registered apenas para obter managed e o pacote pode ser emprestado. Conferir primeiro retenção de posse em outros chamadores desse helper. |
| 180–188 tell_choice | Resposta ou cancelamento seguida de release, inclusive erro de envio registrado em account_response. Uma resposta por escolha. |
| 191–194 result | Manter conversão opcional para Bundle e delegação a answer. |
| 196–200 failure | Manter mensagem de erro em resultado com dados. O código de sucesso da Activity nessa condição não significa que foi criada uma conta. |
| 202–220 answer | Manter request original, who ausente, content_user_hint −2 e RESULT_OK só quando há dados. Não unificar com consent_result sem considerar seus códigos independentes. |

Em `facades/accounts.rs:311–333`, accounts_shown chama read por tipo, percorre os registros do tipo, calcula visibilidade e clona o nome antes de descartar invisíveis. A coleção tem até 64 contas em `facades/accounts/vault.rs:12,181,537`. Cada read (500–515) obtém diretório e stamp, com metadata do índice (398–409). Sem alteração não há decodificação integral obrigatória. Em alteração há nova verificação em refresh sob lock (469–480), que precisa permanecer. Com T tipos elegíveis há T verificações iniciais, mesmo com zero contas. Uma visão de uma única leitura por pedido mudaria a observação de alterações concorrentes. Planejar separadamente da eliminação das cópias. Não compartilhar essa visão com show_account (242–264), que usa change, trava, relê e só então aceita alteração de visibilidade.

Há outro custo independente. Cada oferta Add clona kind, features e options. PrivateExtras possui corpo em caixa e a clonagem copia o corpo. Com 64 ofertas há até 64 cópias das mesmas opções. A lista pode permanecer em Adding::back. Antes de compartilhar, comprovar que nenhuma modificação do Ask de uma oferta é visível nas demais ou após retorno à lista. A opção interna admitida por BND4 rejeita posições de objetos. Não generalizar isso para todo Intent.

## adding.rs

| Linhas e método | Decisão por chamada |
|---|---|
| 40–55 screen_in | Distinguir ausência de tela de erro ao interpretar o resultado. whole_entries encontra a primeira chave presente, objects_in recalcula posições na subfatia e with_objects permite ler o Intent. Não reaproveitar posições obtidas antes de with e keep_bundle na saída do autenticador. |
| 58–67 names_of | Obtém managed clonando Registered e lê os nomes visíveis ou que o usuário poderia mostrar. Candidato a projeção emprestada do atributo. Falha de leitura vira lista vazia. Ver risco abaixo. |
| 71–103 add_chosen | Atualiza autenticadores após a decisão da janela, limita oito criações, aloca ID, captura os nomes anteriores e registra a operação antes de chamar o autenticador. Há uma segunda busca pelo mesmo tipo dentro de names_of sem evento interveniente. Repassar o managed do primeiro Registered apenas nesta captura. Não congelar managed para o retorno posterior. |
| 105–110 adding | Busca mutável por ID limitada a oito. Não criar índice. |
| 114–152 adding_told | Aceita só a primeira resposta quando Screen::None. Distingue cancelamento, falta de tela e erro. Remove NEW_TASK para haver retorno. No vizinho marca There antes de abrir. Na própria sessão mantém os extras antes de gerar o lançamento e marca Waits. Revalidar por ID após os efeitos. |
| 155–172 adding_left | Candidato imediato. Clona account_type e o vetor inteiro before inclusive quando a tela já devolveu nome válido para o tipo esperado. Validar nome e tipo emprestados antes de copiar. Consultar names_of apenas na ausência de nome elegível como hoje. Evitar extrair before de forma destrutiva se outra operação ainda puder consultá-lo. |
| 175–199 show_adding | Manter observações de arriving antes e depois de visit. A primeira evita cancelar abertura em curso. A segunda identifica o novo token. O cancelamento pode modificar a fila. Verificar takes_another depois dele. A transição Waits → There transfere o lançamento antes de chamar visit. |
| 202–212 adding_finished | Manter correspondência do token com Open e só então converter o resultado. Outra tela não pode concluir a operação por posição. |
| 214–230 added | Remover pelo ID antes de forget_adding e dos callbacks. Conservar a ordem das demais operações. Conclusão bem-sucedida passa novamente por account_chosen. Cancelamento recupera a lista anterior quando não vazia. |
| 232–241 adding_failed | Preservar checagem lives e presença do request antes da entrega. Registrar falha sem nova entrega. |

Em `authority/neighbors/screens.rs:95–119,245–272`, a abertura de sistema para adição pode localizar o pacote sem a visibilidade comum. O retorno é correlacionado com ID e UID do vizinho. A solicitação é retirada antes de screen_left. `authority/neighbors.rs:512–535` atualiza registros, abandona a relação anterior antes de avisar o solicitante e remove pendências por ID em forget_adding. A abertura local usa `handoff.rs:1365`. Esses limites de sessão impedem substituir a checagem posterior de identidade por uma consulta à lista mostrada.

Em `accounts.rs:914–941`, account_result lê screen_in na saída reconstruída para guardar o componente da sessão. tell pode voltar a chamar screen_in em adding_told se o destinatário for Asker::Adding. Essa segunda decodificação pode ser evitável com transferência do resultado já analisado. O primeiro caminho descarta erros para obter Option de componente. O segundo precisa dos três estados de retorno e de uma nova decisão de abertura. Preservar também Asker::Other e a verificação de flags e pacote de own_screen (1049–1069), aplicada antes de reconstruir o Bundle.

**Hipótese de correção a isolar.** Se a leitura inicial de names_of falhar, before fica vazio. Se a leitura posterior tiver sucesso e a tela não trouxer nome, uma conta que já existia pode ser escolhida como nova. Isto não demonstra divulgação efetiva. show_account ainda verifica o registro e a visibilidade. Reproduzir com duas leituras controladas antes de decidir se uma referência inicial indisponível deve cancelar somente a inferência por diferença. Não modificar essa política em uma redução de cópias.

## consent.rs

| Linhas e método | Decisão por chamada |
|---|---|
| 34–45 line | Filtra controles e marcas direcionais, guarda até 81 escalares e percorre novamente até o 81º para acrescentar reticências. Candidato menor a iterador filtrado com take(80) e consulta do próximo. Preservar o limite em escalares, inclusive conteúdo removido depois do limite. |
| 48–68 bundle_of | Ordena por hash Java, grava comprimento de parcelables, desloca posições para o corpo, copia para envelope com magic e soma oito a cada posição antes de reler. Candidato a formar o envelope diretamente em Writer, registrar posições já absolutas e corrigir o tamanho. Conservar a classificação real e MAX_PARCEL no leitor. |
| 72–107 screen | Monta dois níveis distintos. O interno carrega Account, tipo, AccountAuthenticatorResponse com nó local e UID. O externo carrega o Intent. Não eliminar o segundo enquadramento. allow_node irrestrito está circunscrito aos valores locais recém-construídos. Não reaplicar a permissividade ao Intent enviado de volta pelo aplicativo. |
| 110–113 Consent::id | Manter o acesso de Sessions::waits, sem exposição adicional. |
| 116–118 Sessions::consent | Busca de leitura por ID para formar o propósito. Coleção limitada a 64. |
| 121–131 Sessions::consent_of | Exige o componente e procura nó em consentimento ainda vivo. nodes() cria vetor mesmo para mera associação e depois há busca por consentimento. Uma consulta emprestada pode evitar a cópia. Preservar precedência pela ordem dos consentimentos e ausência de correspondência para null, handles e IDs retirados. |
| 134–139 token_allowed | Precisa de conta e tipo. A consulta à fachada decide concessão por conta, pacote e tipo. Não reutilizar entre processos ou após ação da janela. |
| 142–174 ask_consent | Atribui ID, captura os dados do pedido, prepara a tela, encerra o mais antigo ao atingir 64 e insere o novo antes de responder. Isso permite que passes reconheça o nó na emissão. Preservar release imediato em falha ou quando launch é falso, e a retenção enquanto aguarda resposta em caso positivo. |
| 177–186 consent_purpose | Resolver o propósito com o pedido vivo e higienizar os três campos. Não confiar nos textos da tela retornada. O resultado contém dados identificáveis e não deve ser reproduzido em logs de piloto. |
| 190–217 end_consent | Retirada por ID antes da alteração de autorização e de respostas. A negativa evita acesso à fachada, mas ainda clona package e, com response, monta o Bundle retry antes de descartá-lo. Candidato prioritário a emprestar o pacote e construir retry apenas quando saved. Nunca substituir saved por allow. |
| 220–226 drop_consents | Retira todas as ocorrências por resposta e libera por ocorrência. Possível repetição de busca e movimentação, mas há no máximo 64 e a liberação pode ter efeitos observáveis. Manter até prova de equivalência também para chamadas diretas. |
| 229–244 consent_result | Constrói retry inclusive quando allowed é falso e filtra depois. Compartilhar uma função privada de produção com end_consent e chamá-la somente no caminho aceito. O código de saída é definido por allowed mesmo se a construção falhar. |

`grants.rs:286–306` conclui primeiro o pedido original e só depois decide se a Activity ainda espera resultado. Uma única aceitação pode gerar resposta Binder e ActivityResult. São duas comunicações legítimas. Evitar armazenamento global do Bundle ou compartilhamento de autorização entre concessões. `facades/accounts.rs:223–239,267–286` consulta concessão e aplica alteração com checagem de existência e limites. Negar quando a gravação falha continua obrigatório.

## Seletores candidatos e referências

Propostas para novos casos isolados. Não foram cadastrados, compilados ou executados.

1. **ACC1 test_retry.** Contar construções de retry com e sem response e request. Zero para negativa, falha de persistência, ID já retirado ou morte. Preservar códigos, sequência de registro e envio, dados e liberações em sucesso e em falha do envio. Com os dois destinatários admitidos, verificar ambos.
2. **ACC2 test_add_snapshot.** Medir buscas em authenticator no início da adição e cópias grandes de before no retorno com nome válido. Testar cancelamento, tipo errado, conta removida, alteração entre capturas, falha de uma leitura e nono pedido. Separar o controle de falha inicial da decisão sobre a política de recuperação.
3. **ACC3 test_offers.** Contar clones de opções e consultas de visibilidade com vários tipos, inclusive excluídos, seleção, cancelamento de adição e retorno. Confirmar limites independentes e ordem estável. Registrar quantas chamadas a stamp ocorrem antes de considerar uma leitura compartilhada. Não usar dados de conta reais.
4. **ACC4 test_consent_wire.** Montar valores sintéticos nos dois níveis. Comparar bytes e posições antes de reduzir gravações. Exigir componente correto, ID exato, nó retirado, múltiplos nós, texto adulterado sem efeito na decisão, ausência de autoridade em dados sem posições, falha de montagem e resposta única.
5. **ACC5 test_screen_decode.** Contar leituras de tela no mesmo resultado já reconstruído. Distinguir ausência, erro e presença, origem local ou externa, resposta repetida, token perdido e fechamento durante visit. Nunca substituir a revalidação após um efeito por contagem antiga.

Os casos congelados em `activity/authority/neighbors/tests/accounts.rs:393–530,642–757,1319–1443` já documentam permissões delimitadas, morte, limite, restrição por filtro e criação local e externa. Não equivalem a contagem de custo nem foram executados nesta revisão.

O [fluxo de escolha do AOSP](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/accounts/ChooseTypeAndAccountActivity.java#310) distingue cancelamento, procura da conta adicionada e retorno de erro em Intent. A [tela de concessão](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/accounts/GrantCredentialsPermissionActivity.java#178) separa retry e erro de cancelamento. [Account](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/accounts/Account.java#109) trata um identificador de acesso além dos campos da chave. As consultas ao tag android-15.0.0_r1 falharam no provedor. As referências confirmadas são da linha master, sem comparação diferencial ou reivindicação de equivalência de versão. Nenhuma nova configuração foi proposta para o Settings.
