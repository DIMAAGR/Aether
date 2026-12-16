# Retomada gráfica de 16/12/2026

Mesmo Mac Apple Silicon, 8 GB, macOS 27.0, Rust 1.100.1, build release com Keystore. As instalações vêm de [signed.lock](../../../tests/fixtures/visual-probes/signed.lock). Os identificadores curtos abaixo designam lotes locais em `target/differential/m05-suite-*`. O coletor evidence-run preservou os fluxos e o código de saída com restauração do umask no subprocesso.

## Despertar e persistência

Às 07h15 o display principal já estava ativo, mas o observador 013613.C8CCrIcR ainda aguardava. Encerrei o observador com SIGTERM (143). A verificação 071551.iW6FUWQR reconheceu a tela disponível. O observador novo continua reagindo às notificações e consulta novamente o display após no máximo 60 s de espera em execução. Falta novo ciclo real de sono. Nenhum comando acorda ou desbloqueia o Mac.

No lote 4188ced8b2 ambos os Counters apresentaram e fecharam, mas o arquivo de configurações seguras mudou. A verificação integral reprovou ambas as sessões. O registro android_id ficou intacto. O log anterior das 03h39 UTC mostrava STATE_TRUE, dentro da agenda Android 22h–07h. Às 10h16 UTC apareceu STATE_FALSE e o motivo !meetsSchedule. No [ScheduleConditionProvider do Android 15](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/notification/ScheduleConditionProvider.java), evaluateSubscriptionLocked chama removeSnoozed fora da agenda. saveSnoozedLocked grava a lista mesmo vazia.

Somente no preparo sem Activity, o validador admite a primeira publicação desse registro pelo Android. Exige a observação da avaliação negativa, valor e padrão vazios, campos exatos, proprietário android e ID decimal distinto. O Aether não escreve o valor. Aberturas continuam exigindo identidade e arquivo inteiro inalterados. Uma instalação preparada dentro da agenda pode ainda falhar ao atravessar o limite pela primeira vez. O lote b8935b7834 preparou Hello, Input e Layout sem grant ao APK e repetiu até a estabilidade byte a byte. O controle 071831.HoZWJi8r incluiu recusa de alterações de valor, proprietário, ID, flags e evidência ausente.

## Janelas simultâneas

| Lote | A | B | Apresentações A/B | Resultado |
|---|---|---|---|---|
| bb97f043d1 | Counter 19431 | Counter 19432 | 65 / 68 | A de 0 a 2, B de 0 a 3, A voltou a 3 após B sair |
| 5ca210641a | Counter 19435 | Layout 19436 | 80 / 32 | B redimensionou e rolou, A retomou e chegou a 3 |

Volumes separados, PIDs e gerações distintos. Os cliques locais atravessaram AppKit e o canal Android. Cada sessão teve 44 filhos recolhidos sem retirada forçada. O teste verifica conteúdo e eventos além dos recibos. Não cobre dois consumidores no mesmo volume, uma transação cruzada maliciosa ou mudança de densidade Android. Os pares acima antecedem a alteração de retirada de foco.

## Retirada de foco

No lote c132e0f7ab o controle interrompeu o worker Android B antes de finish. O primeiro erro registrado no compositor foi InvalidData no byte 2216 do parcel de 2332 bytes, logo após o tamanho de FocusRequest. A transação falhou com -22 e android.anim morreu em SurfaceControl.nativeApplyTransaction. A versão anterior exigia sempre um handle. O [AIDL Android 15](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/android/gui/FocusRequest.aidl) admite token nulo. A implementação mantém as três situações distintas.

- Ausência de solicitação preserva o foco sujeito à reconciliação da cena.
- Token nulo retira a concessão no commit da transação autorizada e substitui inclusive um pedido pendente. A entrega ao InputFlinger continua dependente da confirmação do listener.
- Token presente exige handle traduzido e diferente de zero, canal, janela, geração e identidade admitidos. Truncamento e display diferente de zero continuam inválidos.

No lote 160f0f2b08 a decodificação avançou e a cena recusou a transação com -1 por propriedade. O controle recusou o resultado com a exceção do WindowAnimator. O ajuste seguinte trata a remoção explícita de uma camada da hierarquia, reparent(null), como retirada do canal anterior. Uma transação recusada deve preservar o canal e uma nova associação exige nova validação. As referências Binder permanecem vivas até o commit. O teste de cena exerce tentativa alheia, falha após retirada na mesma transação, retirada válida, reanexação sem canal e associação explícita. Os 41 testes de display passaram em 073247.Fc2yDL6y.

O lote 1368138960 confirmou a retirada de foco, zero janelas de entrada, destruição de camadas e sobrevivência do animador na sessão interrompida. O par foi reprovado. A recebeu eventos de usuário além dos automáticos e B recebeu dois cliques dos três previstos. Nenhum gesto foi descartado para ajustar a contagem. O título de todas as janelas instrumentadas agora informa AUTOMÁTICO · NÃO CLICAR. A rota comum mantém o título do APK.

## Comparação de pixels

`python3 tests/differential/visual_regions.py target/differential/m05-suite-32741c0967` compara os PNGs confirmados aos arquivos Android fixados pelo SHA-256 da [referência](../069-referencia.tsv). O blit vem do destino Metal da janela antes da composição do macOS. O controle lê o centro mais próximo na grade 1200 × 2667 para cada centro da referência 1080 × 2400. Usa RGB em sRGB, sem excluir barras ou áreas com grande diferença. As regiões de texto seguem os limites registrados e o botão usa a faixa imediatamente abaixo do contador. O erro médio absoluto por canal resulta de absolute / (3 × count). Ink conta pixels com diferença maior que 32 em pelo menos um canal em relação ao canto superior esquerdo da imagem correspondente. FirstRGB é o primeiro pixel de cada região. As somas RGB são por canal.

Na leitura 072015.YGu6pPob, o erro médio absoluto do Hello foi 1,34 na saudação. O Counter inicial teve 0,61 no valor e 2,89 no botão. O Layout teve 30,79 na área rolável e 30,00 nas margens abaixo do título. Ambas começam com cinza 220 no Android e 250 no host. A árvore XML da referência registra ScrollView com foco. O destaque de foco é hipótese a confirmar com estados equivalentes. O título e as linhas são legíveis, mas o diferencial de pixels segue aberto. O último quadro de Input e a rolagem parcial de Layout não têm referências de pixels equivalentes.

## Concorrência e encerramento

Em 0b5db3bd34, A apresentou 79 quadros e B apresentou 65. O controle negativo usa somente o subprocesso Android supervisionado da segunda instalação. O lote 0b5db3bd34 confirmou três gestos antes da falha. B perdeu o worker com SIGKILL antes de finish, retornou 5 e exigiu retirada forçada do apresentador. A retirada da prontidão foi observada no supervisor. Não houve recibo de fechamento normal de B. Cada sessão recolheu 44 de 44 filhos ao longo da execução. A usou a rota normal. Os ambientes são distintos, inclusive para o mesmo APK.

No lote 63fa927aa7, o supervisor verificou a morte de Hello tarde demais, após retirar SystemServer. Agora registra a perda antes da retirada e ainda confere o código de saída no encerramento normal. O Counter recebeu entrada extra. A compilação de coleta aceita somente o evento AppKit síncrono daquela janela durante o gesto automático. A execução interativa comum continua aceitando entrada do usuário.

## Histórico de apresentação

No lote fda515d8da, Hello, Counter, Input e Layout passaram com 1, 68, 17 e 34 apresentações. A [comparação regional](regions.jsonl) cobre os estados com referência. A [auditoria das dez sessões](frames.jsonl) foi executada separadamente com visual_frames.py após essas baterias. O executor agora também exige essa verificação em cada execução. Cada um dos 509 quadros principais tem produtor, camada, sequência, recibo do Metal e devolução do buffer anterior quando aplicável. O último buffer de cada sequência não tem sucessor. O histórico sozinho não prova o descarte final.

A camada PopupWindow do Input teve dois buffers adicionais com proprietário e produtor conferidos. Nenhum foi apresentado. A projeção atual de um painel precisa de composição auxiliar antes de declarar equivalência visual da seleção. O redimensionamento da janela também não prova reconfiguração da superfície Android em duas densidades.

O lote 8464353443 falhou com um gesto concluído em B antes da perda. O controle passou a registrar cada envio e a aguardar foco por até dois segundos adicionais na sequência, sem repetir um gesto já despachado.

O lote 991eab659c repetiu o controle negativo com auditoria integrada. A e B tiveram 62 e 65 apresentações. B confirmou as seis ações de entrada antes da perda. A retomou o foco, processou o clique final e saiu com 0. B retornou 5 conforme exigido. Cada supervisor recolheu 44 filhos. O primeiro quadro observado chegou em 15,669 s para A e 18,621 s para B. Uma execução instrumentada com sobreposição não estabelece baseline de desempenho.

## Regressão

O controle isolado de identidade e histórico passou em 9/9 (074328.IYDC5l7v). A primeira regressão d074 passou em 22/23. A abertura do volume persistente m05-close-b também cruzou a agenda pela primeira vez. A identidade permaneceu inalterada. A inspeção independente 074713.vRlRDrHl conferiu o registro de agenda vazio, proprietário, ID e avaliação negativa no log dessa sessão. A tentativa continua reprovada. A regressão seguinte 788c0f02fe passou em 23/23 com o mesmo volume, hash integral igual na entrada e saída, cinco recusas, seis verificações de revogação, 42 filhos recolhidos e prontidão retirada. A etapa M00 executou tests/verify.sh com 394 testes Rust aprovados. O primeiro cruzamento de agenda em outros volumes continua sujeito ao mesmo oráculo.
