# AET-169 · G12.4 · Controles internos da Calculator

Coleta dirigida em C. No build counter-audit 97 do Mac ARM64, Calculator 1.4.0, usar uma sessão QuickCore por botão, sem links, compartilhamento, compras ou alteração de preferências. O executor exige 60 s ociosos e confere a tela completa antes do toque. Referências RGBA calculadas com o digest de app_script.swift nos snapshots Metal de 6ec0abcbdc (110552.1kAqfsAR após erro de inicialização do leitor Swift em 110537.y559550m).

Plano. Em cada controle confirmar toque entregue, quadro novo e retirada ordenada. Inspecionar separadamente o destino em relação à ação e a primeira falha Java/Binder. Uma captura concluída não aprova a função do destino. A volta preservando o cálculo ainda exige teste após admitir a nova profundidade.

O [instrumento](calculator_controls.py) gera e arquiva o roteiro a partir do controle existente. Usa o mesmo executor de sessões com rotação de lotes. Com o build de auditoria em target/audit-169/release/aether e o desktop ocioso, via evidence-run com umask restaurada, começar por `python3 -B tasks/evidencias/169/calculator_controls.py length appearance faq`. Cada item recebe uma abertura isolada. Após investigar a causa comum, expandir para `area volume mass temperature time speed pressure energy widget language licenses`. Não há botão de compra, compartilhamento ou link externo na lista.

Critérios de captura. O teste substitui o recorte do título por um único match sobre todos os pixels da tela laboratorial antes de tocar o botão. O executor só prossegue quando o recibo da tela correta coincide. Exige o passo e a coordenada exatos do toque, snapshot de um quadro posterior, hash da captura e encerramento com revogação. O diagnóstico de sucesso visual e funcional exige inspeção separada. Não usar o status de captura como aceite da Calculator.

Controles offline em 21/12/2026. `python3 -B -m unittest discover -s tasks/evidencias/169 -p calculator_controls_test.py` via evidence-run, máscara original restaurada, 2/2 em 110732.xUhWqU5s e 110747.UMCOORF9 após incluir os nove tipos de conversão. Cobrem referências de entrada para 14 botões, desvio da coordenada, repetição de quadro, captura adulterada e falta de revogação.

## Primeira coleta de falhas

21/12, lote 20261221-140846-5e7548834a, evidence-run 110846.dXE2a4ew, umask restaurada, saída 1. Foram reprovados os três casos após completar a espera de ociosidade. Todos apresentaram a tela inteira esperada, entregaram o toque e ficaram no mesmo quadro até a captura seguinte.

| Tela | Botão | Passo | Quadro | Primeira falha compartilhada |
|---|---|---:|---:|---|
| Unit converter | Length | 12 | 16 | startActivity recusado |
| Settings | Customize appearance | 16 | 68 | startActivity recusado |
| About | Frequently asked questions | 16 | 62 | startActivity recusado |

Em todos os casos, activity-authority nó 2 código 1 UID 10009 retornou exceção -7 por `no available private Activity slot`. A pilha inclui IActivityTaskManager.java:2069, Instrumentation.java:2000 e Activity.java:5874. Exceção fatal java.lang.UnsupportedOperationException na thread principal, embrulhada por InvocationTargetException em Length. A falha da apresentação em Length ocorre depois. Não houve dependência de Toast demonstrada nestes três casos. O motivo de recusa precede a resolução do pedido, portanto ainda não prova qual componente seria selecionado.

Repetir os três após corrigir o contrato comum de navegação, inspecionar o novo destino, verificar duas voltas e a expressão 7+8 antes de avaliar 15. Restam onze botões sem execução. Preservar o controle de componente, chamador, token, usuário, afinidade e a retirada da tela no topo.

## Após a extensão da pilha de visitas

Em 21/12 os lotes 86ec6605f5 e d4f785e0e0 (111413.aHLMm1uA) produziram 12 destinos em 14 toques. A inspeção dos snapshots after confirmou telas de comprimento, área, volume, massa, temperatura, tempo, velocidade, pressão, energia, aparência, perguntas frequentes e licenças. Widget permaneceu em Settings e a exceção -7 por atributo de launcher desconhecido ou duplicado matou a thread principal. Language permaneceu em Settings e duas transações startActivity voltaram com -2 por pedido malformado. Não admitir essas imagens de Settings como oráculos de destino.

Para os 12 destinos confirmados usar `python3 -B tasks/evidencias/169/calculator_controls.py --back length appearance faq` e, em outra coleta, substituir os três nomes pelos outros nove. A faixa superior de 1080×150 inclui seta e título. Hash RGBA obtido do PNG apresentado usando digest do app_script.swift (111457.046YPbZ2, 111549.6F4nWNub e 111617.AmkQvH1p). Após o toque em voltar, exigir nova apresentação que coincida com a tela inteira do pai. A segunda volta exige 7+8, seguida por = e 15 nos mesmos recortes das fixtures iniciais. Sem --back permanece disponível o modo de captura para diagnosticar novas telas.

111712.8AM2sWZ1, 3/3 unitários offline, umask restaurada. Controles negativos para destino, pai, expressão, resultado e revogação ausentes. Não comprova o retorno no aplicativo.

## GitHub e Widget

No lote f5515d3fcf o destino de Widget apareceu sem seta de volta, apenas com controles de cor e OK. Não usar toques de confirmação num controle de navegação sem persistência. A volta requer outra entrada.

Para o caso de navegador usar `python3 -B tasks/evidencias/169/calculator_controls.py --back github` exclusivamente com o binário de auditoria. O roteiro verifica a tela Sobre antes de tocar GitHub, exige um único recibo `web handoff resolved, automation denied` entre o toque e a volta, confirma 7+8 e calcula 15. A negativa automática ocorre no apresentador após resolver o manipulador do host. Não comprova abertura real do navegador. A tela Sobre pode permanecer sem novo quadro durante a recusa. Testes offline 112537.LAL6ev3c, 3/3 com umask restaurada.

## Controle dirigido de GitHub e Contributors (21/12)

No lote 6ec09eeb25, 112615.emweAlup, o controle --back github passou 1/1. About no quadro 67, recibo de resolução e recusa automática único, expressão restaurada no quadro 119 e resultado 15 no 129, revogação confirmada. O clique não produziu exceção fatal. A operação externa real permanece pendente.

Em 71c385f6d3, 112650.xyDU7uJK, Contributors abriu com as seções de desenvolvimento e tradução. Faixa visual conferida em 112705.Wc8xFgTo. Em eefb33b808, 112713.9i6wxskz, --back contributors passou 1/1, About no quadro 65, Contributors no 67, About no 68, expressão preservada no 189 e resultado 15 no 199. Unitários 112739.MrkF2hEo, 3/3. Máscara original restaurada via evidence-run nas coletas.

Inventário remanescente dos controles visíveis na referência 6ec0abcbdc. Settings inclui compra do Fossify Thank You e os dois interruptores de vibração e suspensão. About inclui Known issues, contato por e-mail, Invite friends, Donate to Fossify, Reddit, Telegram, Privacy policy e linha de versão. Não tocar itens com possíveis efeitos externos, estado persistente ou ação incerta neste conjunto. Planejar controles isolados por contrato. As telas de personalização apresentam tema, cor do ícone e fonte, que também exigem isolamento de preferências. Este inventário não aprova esses destinos.

### Controles de navegação externa · 21/12

No apresentador de auditoria a resolução pelo Mac precede a recusa obrigatória da saída para o navegador. Aplicar a mesma prova de GitHub a issues, reddit, telegram e privacy. Exigir um único recibo no intervalo do toque até a volta e a preservação do cálculo. Se a operação real divergir, identificar a primeira chamada e separar o controle. Não incluir doação, compra, convite ou envio de e-mail nessa autorização. 113037.1A1MQQ5E, 3/3 controles offline.

Três contratos separados para G10.3, sem serviço na inicialização.

- VIEW web implícito. A janela pode entregar o endereço ao navegador padrão mediante gesto. Confirmar abertura manual em produção. A auditoria não transfere a URL.
- [Custom Tabs](https://developer.chrome.com/docs/android/custom-tabs/overview). Investigar somente diante de um cliente observado. Verificar descoberta do serviço, sessão, callbacks, política do navegador, navegação, retorno e revogação. A resolução de VIEW isoladamente não demonstra essa capacidade.
- [WebView](https://developer.android.com/develop/ui/views/layout/webapps/webview). Hipótese para estudo futuro com [WKWebView](https://developer.apple.com/documentation/webkit/wkwebview) criado sob demanda na janela do aplicativo. Validar a API e o provedor Android, composição com superfícies, foco, acessibilidade, cookies e armazenamento isolado por identidade, permissões, redirecionamentos, callbacks, isolamento de scripts e encerramento. Não conceder acesso a arquivos ou pontes nativas implícitas. Manter a capacidade indisponível até demonstrar o contrato requerido. Nenhuma dependência de Node ou Electron.

114517.zW7WnyNr, lote 26240f237e, auditoria 98. --back language issues reddit telegram privacy passou 5/5. Idioma exibiu 23 opções representáveis e cancelou. Os quatro links resolveram navegador e recusaram abertura automatizada. Retorno e 15 em cada caso. Não implica entrega externa real, troca persistente de idioma nem Perfect.
