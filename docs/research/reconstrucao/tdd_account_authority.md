# AET-249 · Respostas e custo de acompanhamento de contas

Plano anterior a qualquer execução, a partir da [revisão de accounts.rs](revisao_autoridade_contas.md). Alvo proposto em `src/subsystems/android/activity/authority/accounts.rs`. A correlação de ID e UID em account_done fica fora desta mudança e tem diagnóstico próprio na revisão. Não alterar autorização, ordem de efeitos, inscrição de morte ou política de exposição de dados.

## Reprodução prevista

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.account_authority.AccountAuthority.MÉTODO
```

Uma seleção por processo, quando a janela for liberada. O piloto usa rustc edition 2024, a medição de alocação de WIRE1 e os extratores dos pilotos de contas. Compila as funções reais de envio, processamento de resultado, encerramento e emissão de notícias com Bundle, Reader, Writer e Kept. Substitui armazenamento, sessão do outro aplicativo, UI, transporte e retenções de serviço por dados controlados onde aplicável. Não acessa conta real, app instalado ou credencial. A prova de liberação observa a chamada da autoridade para o serviço e não substitui o teste de watch e forget do Binder.

### R249-AUTH1 · test_response

Instrumentar a entrada de Writer::interface. O Red esperado é uma escrita de cabeçalho descartada em cada Choose, tanto com hold permitido como com hold recusado. Exigir zero nas duas variantes, mantendo duas escritas para os controles Result e Error. Asserções sobre os bytes da interface, handle de resposta, palavra de presença, posição do nó local e texto da mensagem permanecem também com falha simulada de envio. Na escolha o solicitante original já detém uma referência. O hold adicional sustenta a espera da janela depois da liberação original por tell_asker. Recusa não pode produzir painel, envio ou saldo. Mover a construção de Writer para as variantes que enviam imediatamente sem duplicar o contrato de emissão.

### R249-AUTH2 · test_news

Contar alloc e realloc dentro de tell_account_news quando a fachada está ausente ou não há eventos. A clonagem do nome do pacote deve aparecer no Red e desaparecer nos dois casos finais. Com evento, verificar os dois formatos de emissão, as flags, a presença do pacote só na entrega dirigida, a ordem e o esvaziamento da fila. Uma recusa do primeiro broadcast não deve impedir o geral. Emprestar a identificação na consulta e só dar posse ao Intent quando o destinatário existir.

### R249-AUTH3 · test_result

Comparar pares de chamadas com a mesma informação de resultado e pedidos que variam apenas em features e options. A carga maior contém 64 strings e um texto de 4096 caracteres. O objetivo é a mesma quantidade de chamadas ao alocador em cada par. O Red esperado é o clone do pedido completo na volta. A fixture representa um estado interno para observação de custo e não afirma que todas as combinações de campos seriam emitidas pelo leitor AIDL. Preservar Save, remoção, confirmação, filtragem de token, resultado booleano e erro de corpo inválido. Uma repetição tardia do mesmo ID não deve gerar novo envio ou unbind. O serviço de prova requer remoção da sessão e saldo zero do solicitante antes de unbind.

Restringir a transferência aos campos usados na avaliação de resultado, sem deslocar estados vivos durante callbacks. Manter reconsulta por ID depois de efeitos e comportamento distinto de resultados com tela. Os pilotos ACC5 e os de contas da integração continuam necessários para este último caminho. Não antecipar a conclusão terminal usando apenas presença de chave no corpo original.

## Limites e reversão

Reverter cada método separadamente se houver mudança nos efeitos, dados de saída, mensagens de erro ou sequência de liberação. As medições são de chamadas de um binário isolado, sem estimativa de latência ou consumo global. Não há configuração ou dependência Android nova. Nenhum resultado de execução foi registrado nesta etapa de preparação.

## Execução em 28/12/2026

Base `40648878`, macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), edição 2024. Prefixo das evidências `run-20261228-`. Cada invocação executou um único seletor. As montagens iniciais `225939.rhu5iW5a`, `225940.5WdMbECv` e `225940.72On0Mqt` falharam no extrator por pontuação divergente no comentário de fim. Corrigido o marcador na montagem do piloto, sem computar essas falhas como Red.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R249-AUTH1 | 225952.8b5AHFqI | 230035.Ww7dBMlq | 230111.nObiO57V |
| R249-AUTH2 | 225955.WBO2qeMg | 230037.GidjQyvk | 230114.syVlF2Rg |
| R249-AUTH3 | 230022.EJHQtztZ | 230055.5Zy3oQrK | 230115.cRY8MFOO |

O primeiro Red de AUTH3 `225956.GWozMuYO` mostrou uma chamada extra na primeira mensagem de erro em stderr. Acrescentado controle de entrada com 513 chaves antes da comparação de custos para testar rejeição e inicializar stderr fora do intervalo medido. O caso excedente deve devolver ON_ERROR sem gravar token e encerrar a ligação uma vez. Esse controle trata uma entrada acima do limite e não resolve a hipótese independente de crescimento de um resultado reconstruído para 513 entradas.

### Decisões e medições

**AUTH1.** account_response só constrói o Writer e escreve a interface para Result e Error. A escolha continua com hold antes de exibir, um único saldo em espera após a liberação original e saldo zero se falhar a aquisição. Nos dois caminhos de escolha juntos, os cabeçalhos descartados passaram de dois a zero. Os controles de envio mantiveram o formato do nó listado e o erro, inclusive quando o destinatário de prova devolveu falha.

**AUTH2.** tell_account_news empresta o nome do pacote até decidir se existe emissão dirigida. Os cenários sem notícia e sem fachada passaram individualmente de uma alocação a zero, sem realocações. Quando há ouvintes, recusar o primeiro envio continua permitindo o geral. A consulta continua consumindo a notícia uma única vez.

**AUTH3.** account_result calcula a posição da sessão e conserva apenas código e destino por valor. account_outcome empresta o pedido na posição recebida, sem clonar o corpo, criar pedido alternativo ou retirar o pedido da sessão. Não há callback entre a localização e o empréstimo. A decisão de continuação fica pronta antes de keep_bundle. Persistem a reconsulta por ID após efeitos e o tratamento distinto da entrega terminal. O dublê de ACC5 passou a receber usize em vez de &Ask. Essa foi a única linha alterada em account_choice.py. O seletor test_screen_decode repetido em `230115.Zhi8GQrZ` saiu com código 0 e uma decodificação por destino local ou vizinho.

| Resultado | Alocações Red pequena / grande | Alocações finais pequena / grande | Realocações por entrada em ambas as versões |
|---|---|---|---|
| GET_AUTH_TOKEN | 38 / 104 | 35 / 35 | 7 |
| REMOVE_ACCOUNT | 32 / 98 | 29 / 29 | 7 |
| CONFIRM_CREDENTIALS | 35 / 101 | 32 / 32 | 10 |
| HAS_FEATURES | 19 / 85 | 16 / 16 | 10 |
| Corpo inválido em cada código | 7 / 73 | 4 / 4 | 5 |

As mensagens esperadas de erro nas provas negativas são origens simuladas de recusa de aquisição, falha de envio, recusa de broadcast, conteúdo inválido e falta de tela. Nenhum controle exigia ocultá-las. Não houve Cargo, execução de testes legados, bateria ou diferencial nesta unidade.
