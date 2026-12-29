# AET-249 · Escolha de conta e retomada

[Revisão por método](revisao_escolha_conta.md). Pilotos separados em `tests/reconstrucao/account_choice.py` com Intent, Bundle, wire, Kept e os três módulos de contas. Consultas de fachada, abertura de sessão, entrega de mensagens, autenticação e registro de resultado utilizam dublês sem armazenamento real. Nada concede visibilidade real. Medição dos efeitos a partir da entrada autorizada na autoridade.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.account_choice.AccountChoice.MÉTODO
```

- ACC1 test_retry mede construções descartadas em negativa explícita, falha de gravação e conta ausente. Cobrir autorização efetiva, resposta liberada, órfã ou encerrada.
- ACC2 test_add_snapshot mede consultas do autenticador no início e alocações no retorno explícito, com duas e 64 contas anteriores. Preservar nomes de outro tipo, cancelamento e leitura atual só sob demanda.
- ACC2D test_snapshot_diagnostic caracteriza separadamente falha inicial, ausência legítima, conta inalterada e falha posterior. Não modificar a política com base apenas em contagem.
- ACC3 test_offers mede alocações para tipos excluídos e preserva prioridade, teto de adições e opções.
- ACC4 test_consent_wire conta reemissões intermediárias em bundle_of e confere as posições, componente, concessão do tipo originalmente solicitado e retirada.
- ACC5 test_screen_decode conta chamadas de screen_in entre account_result e adding_told para uma saída já validada. O dublê de account_outcome injeta diretamente a saída, sem provar a validação anterior de classe, identidade ou concessões.

[ChooseTypeAndAccountActivity](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/accounts/ChooseTypeAndAccountActivity.java#352) usa a diferença de contas quando faltam dados do retorno. A [captura](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/accounts/ChooseTypeAndAccountActivity.java#407) antecede a abertura da tela. [AccountManager.getAccountsForPackage](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/accounts/AccountManager.java#730) propaga RemoteException. Uma falha local de leitura não é automaticamente essa exceção. A referência é master, sem prova diferencial.

## ACC6 · Plano após o diagnóstico

O diagnóstico ACC2D anterior à correção (`224420.3UkRUDSQ`) observou inferência positiva depois de erro inicial e também após lista vazia de fato. A continuação de End::Made em added chega a conclude_choice, que chama account_chosen e show_account antes da entrega à Activity. A prova sintética termina antes da concessão e não demonstra divulgação efetiva. O risco identificado é confundir ausência de evidência com evidência de ausência.

R249-ACC6 test_missing_snapshot deve falhar antes da mudança para erro inicial seguido de lista contendo uma conta. Exigir End::Canceled como na ausência de nova conta, sem ler a lista atual quando não há base de comparação. Uma lista inicial válida e vazia permite a diferença. Retorno explícito válido com nome e tipo do autenticador continua válido, sujeito às verificações finais de visibilidade. Tipo alheio nunca substitui a evidência ausente. Manter a recusa se falhar a leitura de retorno.

A mudança é uma decisão local sobre falha de leitura. O AOSP exige uma captura para a diferença em seu fluxo normal, mas a propagação de exceção remota não especifica como recuperar uma falha local de arquivo nesta implementação. Os casos normais e cancelamento são comparáveis com autenticador e app próprios na suíte diferencial. Injetar indisponibilidade no armazenamento privado do Aether não tem equivalente público idêntico no aparelho de referência. Esse controle negativo é local.

## Resultados de 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), edition 2024. Um seletor por processo. Prefixo local de evidência `run-20261228-`. Os seis Reds falharam nas verificações planejadas. Green e Refactor passaram um caso por invocação. ACC2D permaneceu controle diagnóstico separado, com sua saída original preservada.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R249-ACC1 | 224411.vekF4qqQ | 224452.8sPNWKff | 224730.nRalagHO |
| R249-ACC2 | 224419.Le21CE1E | 224454.iHF2yAJv | 224732.WIVFUq0M |
| R249-ACC3 | 224420.uxQvb9kJ | 224639.EHZpJzMV | 224733.PTRox0ye |
| R249-ACC4 | 224556.57nQ2OXX | 224642.Ci0ESIyG | 224734.AFZotcz7 |
| R249-ACC5 | 224607.BiR0vrSi | 224642.VlZxyDrS | 224734.Yv9yAKNu |
| R249-ACC6 | 224752.tyzcojdr | 224823.ybbsMl7Y | 224834.Yfz9nvPh |

Red inicial ACC4 `224421.5avlmErq` já apontava duas cópias. O Red da tabela acrescentou comparação de todos os bytes e posição aninhada com um emissor de referência que usa Writer e ordem de hash explícita sem os construtores de Intent ou Bundle. O Red inicial ACC5 `224422.wsHQ0xST` parou no primeiro pacote. `224559.x5OgokqE` registrou a soma de quatro visitas. O Red final exige uma visita para cada destino individualmente. No Refactor incluíram-se recusa por tamanho excessivo em ACC4 e fim sem tela e com tela malformada em ACC5. Após ACC6 foram repetidos ACC2 `224835.PD9GY938` e ACC5 `224835.wI4czhcD`, ambos com saída 0.

### Comportamento e custo verificados

- **ACC1.** Em `accounts/consent.rs`, end_consent e consent_result consultam retry somente para criar dados de uma concessão salva. O helper retorna imediatamente em recusa. As três combinações negativas com dois destinatários passaram de seis construções descartadas a zero. O pedido é retirado antes da gravação. Falha ou conta inexistente continuam a cancelar, com liberação da resposta registrada. O pacote passa por empréstimo.
- **ACC2.** Em `accounts/adding.rs`, add_chosen repassa managed de Registered a names_of na captura inicial. As consultas de autenticador caíram de duas para uma. Ao retornar, adding_left usa somente a chave explícita quando válida. A medição isolada nesse retorno com duas e 64 contas anteriores passou de 11 e 73 alocações a oito nos dois tamanhos, sempre com uma realocação. Se precisa comparar, consome a lista anterior na transição terminal e consulta a classificação atual. Cancelamento e resposta tardia não abrem nova leitura.
- **ACC3.** Em `accounts/choice.rs`, account_choices filtra antes de clonar o tipo e empresta o pacote e os pares ao ler visibilidade. Com 66 tipos e um elegível, as alocações passaram de 81 para 14, sem realocação. Com todos elegíveis, passaram de 334 para 267 com seis realocações. Permanecem a leitura por tipo e as cópias de opções de cada Ask. A prova cobre ordem da escolha explícita, 64 ofertas de adição e conta do tipo posterior ao limite. Não mede acesso ao armazenamento.
- **ACC4.** Em `accounts/consent.rs`, bundle_of transfere posições relativas à nova entrada de `binder/bundle.rs`, PrivateExtras::from_body_with_objects. As duas gravações intermediárias por PrivateExtras::write passaram a zero. O corpo final continua a ser copiado para a caixa. O leitor exige que a extensão alinhada caiba na fatia, aplica validate_body ao corpo não vazio e compartilha from_field com read, mantendo limite e classificação única das posições. O caminho externo continua a exigir magic. O piloto confirma o componente e o nó exatos, ausência de autoridade sem listagem, retirada do pedido e uso da decisão original mesmo quando os extras recebidos voltam modificados.
- **ACC5.** Em `accounts.rs`, account_result mantém o componente para a sessão e encaminha o mesmo resultado de screen_in, inclusive ausência ou erro, a adding_reply quando Asker::Adding aguarda o lançamento. Em `accounts/adding.rs`, adding_told continua decodificando sob demanda nas demais respostas. A guarda de Screen::None antecede os efeitos. Os dois destinos passaram de duas decodificações para uma cada. A prova simula o componente local e outro pacote com métodos de abertura controlados. Não executa a comunicação entre processos.
- **ACC6.** Em `accounts/adding.rs`, Adding::before e names_of distinguem uma captura ausente de uma lista vazia válida. O Red devolvia a conta preexistente da fixture. No Refactor, erro inicial sem dados explícitos válidos teve uma única leitura e nenhuma inferência. Tipo incorreto produziu o mesmo cancelamento. Nome e tipo esperados continuam aceitos sem leitura posterior. A lista inicial vazia válida teve duas leituras e a nova conta foi identificada. Falha da segunda leitura ou lista inalterada continuam a cancelar. `added`, `conclude_choice` e `show_account` não foram alterados.

Os pilotos locais não substituem a execução das provas congeladas de contas e de integração. Não houve compilação com Cargo, execução de testes legados ou mutação no Git. Nenhuma configuração nova no Settings.
