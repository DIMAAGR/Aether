# AET-185 — Notificações dos apps Android no macOS

**Estado** · Concluída em 23/12/2026, no M07, a pedido do mantenedor. Antecipa da [AET-180](180-segundo-plano.md) a notificação local com o app aberto. Trabalho em segundo plano e notificação com o app fechado continuam no M15.

**Relacionadas** · [AET-182](182-configuracoes-android.md) guarda as escolhas de permissão. [AET-079](079-launcher-macos.md) cria o launcher de cada app.

## Necessidade

Um app que avisa algo ao usuário precisa aparecer na Central de Notificações do Mac, com seu nome e ícone. Hoje nada aparece, e uma notificação com ação faz o app mostrar um erro.

## Fatos levantados em 22/12/2026

| Fato | Fonte |
| --- | --- |
| `enqueueNotification` é aceita e descartada | `facades/channels.rs` |
| Com vários objetos Binder a chamada nem chega ao serviço: `broker denied code=7 bytes=3208 offsets=[300, 2540, 3084, 3176]`. O app recebe exceção e mostra um toast | Fossify Clock, activity-557d486de67b0b0f6a19301a0438d916 |
| Depois da recusa a libbinder avisa que a conexão da thread deixou de funcionar | mesmo log |
| O toast é desenhado na janela, como no Android | `facades/toast.rs`, `android_window.swift` |
| Cada app instalado tem um bundle próprio, com nome, ícone e identificador únicos | `app_launcher.rs` |
| O launcher já lê linhas do Core e escreve pedidos de um byte | `app_launcher.swift` |
| Pela CLI, sem launcher, o processo da janela não tem bundle | `presenter.rs` |

## Decisões propostas

- **Quem publica é o launcher do app**, com `UNUserNotificationCenter`. O macOS mostra o nome e o ícone certos e lista cada app em Ajustes, Notificações. O worker Android não fala com o macOS.
- **Permissão.** A folha do Aether responde ao pedido do app e grava a escolha na AET-182. O macOS pergunta uma vez por app, na primeira notificação. A pergunta única do macOS foi adiada: a resposta dele pode nunca chegar e deixaria o app esperando.
- **O canal manda.** Importância do canal define se há banner, só a lista ou nada. Notificação contínua de serviço, como a do cronômetro, não gera banner a cada atualização.
- **Toast continua na janela.** É um aviso curto do próprio app, sem permissão nem histórico. Levá-lo à Central mudaria o contrato. O erro que ele mostra hoje some com a causa corrigida.
- **Sem launcher**, pela CLI, a notificação não aparece e o log diz isso.

## Partes

| Parte | Dono | Entrega |
| --- | --- | --- |
| 1. Entrega ao serviço | política do Binder | `enqueueNotification` com os objetos que o AOSP envia. Outros continuam recusados |
| 2. Leitura | `facades` | Título, texto, canal, marcas e ações da `Notification`, com limites. Forma desconhecida não derruba o app |
| 3. Estado | `facades/channels.rs` | Notificações ativas, troca pelo mesmo identificador, cancelamento e limite por pacote |
| 4. Canal com o launcher | `window_actions.rs`, `presenter.rs`, `launcher_notices.swift` | Publicar, trocar e retirar. Texto limitado e codificado, sem quebra de linha crua |
| 5. Toque | launcher e `authority/senders.rs` | Trazer a janela e enviar o `contentIntent`. Ação e dispensa enviam os respectivos intents |
| 6. Permissão | launcher, `permissions`, Settings | Pergunta do macOS na primeira notificação. Pergunta única adiada |

## Controles negativos

- Permissão negada no Mac ou no Aether: nada aparece, e o app não recebe erro.
- Outro pacote ou usuário não publica nem cancela.
- Objeto Binder fora dos campos conhecidos é recusado.
- Texto enorme, controle ou quebra de linha não cria comando no canal do launcher.
- Resposta de notificação já cancelada não dispara intent.
- Encerrar o app retira as contínuas e deixa a janela fechar no prazo.

## Critérios de conclusão

- [x] Temporizador do Fossify Clock avisa ao zerar, sem toast de erro. Em 23/12/2026, com o launcher instalado, o mantenedor viu o aviso do macOS e o toque nele trouxe o app. A janela travou em seguida, por um defeito da tarefa corrigido na [AET-192](192-reabrir-telas-da-tarefa.md#tela-que-termina-sem-desenhar--23122026).
- [x] Clock You e Calendar publicam, e o toque volta ao app. Em 23/12/2026, com o protocolo do launcher ([resultado](#toque-nos-três-apps--23122026)).
- [x] Nome e ícone do app Android no banner do macOS. Conferido pelo mantenedor em 23/12/2026, com o temporizador do Fossify Clock.
- [x] Permitir e negar pelo macOS refletem no app e no Aether Settings. Em 23/12/2026 o mantenedor negou e permitiu dos dois lados: o aviso some e volta. O Aether Settings e a CLI passaram a mostrar a recusa do macOS ([resultado](#recusa-do-macos-e-aviso-fixo--23122026)). O mantenedor encerrou a tarefa em 23/12/2026 sem a última conferência: ver a recusa no Settings com o launcher instalado atualizado.
- [x] Controles negativos cobertos por testes. Em 22/12/2026 há teste para outro pacote e usuário, `Notification` cortada em qualquer ponto, texto longo ou com controle e resposta depois de cancelada ou com auto-cancelamento. Negar pelo macOS foi conferido em 23/12/2026. Encerrar com notificação contínua tem [prova local](evidencias/185/notices.swift).
- [x] Testes, `cargo fmt` e Clippy limpos. Repetidos em 23/12/2026.

## Resultados

### Build 118 · 22/12/2026

| Caso | Resultado | Evidência |
| --- | --- | --- |
| Temporizador do Fossify Clock chega a zero | Saída 0, sem toast de erro. O Core publicou "Timer", "Time expired" e o botão "Dismiss" para o launcher | activity-dd44c843a6fc4fec5eb35bf673177692 |
| Resposta do launcher | Toque, dispensa e até três botões voltam ao app. Resposta inválida, repetida ou de notificação retirada não envia nada | testes unitários |
| App de teste publica pelo macOS | Aceito fora de `/private/tmp`, à espera da permissão. Em `/private/tmp` o macOS recusa (`UNErrorDomain Code=1`) | prova manual |

### Build 119 · fixture

[system_ui_campaign.py](../tests/differential/system_ui_campaign.py), lote `20261222-184536-00ca2a8619`, com a [System UI Probe](../tests/fixtures/system-ui-probe).

| Caso | Resultado |
| --- | --- |
| Toast | Aparece e some dentro da janela, uma vez. Não vira notificação |
| Notificação permitida | Publicada e retirada pelo app, sem toast e sem erro. Sessão pela CLI, sem launcher |

**Clique provado em 22/12/2026.** Com a permissão dada no Mac, a notificação da System UI Probe apareceu, foi clicada e o app recebeu o Intent ([AET-192](192-reabrir-telas-da-tarefa.md#resultado-parcial--22122026)). Falta conferir nome e ícone e repetir com os apps do marco. Em 22/12/2026 a fixture abriu pelo launcher num HOME descartável, com `ANDROID_HOME` definido. O roteiro de toques não vale nessa abertura, porque o launcher não usa `-l`, então o toque em NOTIFY também é manual.

**Serviço em primeiro plano, 22/12/2026.** O alarme do Fossify Clock é a notificação de um serviço, que o Aether descartava: ele disparava sem aviso nenhum. Agora `startForeground` a publica, `stopForeground` com `REMOVE` e o fim do serviço a retiram, e `DETACH` a solta. O app não cancela a de um serviço ativo, e só um serviço recebe `FLAG_FOREGROUND_SERVICE`, como no r1. Em sessão real o alarme publicou com alerta (activity-59cb863d036e52ebefe01bca1bf56322). O roteiro imita o launcher: prova que o aviso saiu para ele, não que apareceu na Central. No r1 um canal inexistente derruba o app, e aqui o aviso só não aparece.

`canUseFullScreenIntent` também não era atendida, e o app pedia uma permissão que já tinha. Agora segue `USE_FULL_SCREEN_INTENT`, que o r1 concede na instalação. A tela cheia não abre sozinha: o r1 só faz isso com o aparelho bloqueado ou apagado.

**Versão para a tela bloqueada, 23/12/2026.** O lembrete do Fossify Calendar chegava sem banner: a leitura parava na `publicVersion`, antes do canal. Agora ela é lida até o fim e descartada, só no primeiro nível. Uma dentro de outra não é lida, e o aviso sai sem alerta. Antes activity-8884cbc855f6b89f8c4f40a3d1095e48, depois activity-7f47a35c55d8b8a070c667aabcf8089a.

**Limites:** Imagem, progresso e resposta digitada não aparecem. O som é o do macOS.

### Toque nos três apps · 23/12/2026

O [roteiro](evidencias/185/notice.py) abre o app como o launcher abre e responde ao aviso como ele responde. O banner do macOS e o clique físico ficam fora desta prova. Os três terminaram com saída 0.

| App | Depois do toque | Sessão |
| --- | --- | --- |
| Fossify Clock | Volta ao temporizador. Dois toques seguidos, e o app aceita clique depois | activity-99785e1c16c1009c83f00be4f90a4778 |
| Fossify Clock, alarme das 9:25 | Disparou às 9:25. O toque abre a tela do alarme, com Snooze e Dismiss | activity-3e29cb547696a215129114298befc12d |
| Fossify Calendar | Abre o evento do lembrete. A seta volta ao mês, e a busca abre | activity-5396b6f6d3ffe47e02842b9864316478 |
| Clock You | Abre uma tela nova, que aceita clique. Ela começa pelas páginas de permissão, como no Android sempre que a de alarme falta | activity-94780bf0c76f83e77888ad1e75dd56bf |

### Recusa do macOS e aviso fixo · 23/12/2026

Só o launcher de um app pode perguntar ao macOS se os avisos dele estão permitidos. Ele guarda a recusa nas próprias preferências (`AetherNoticesBlocked`) ao abrir, ao voltar para a frente e depois de perguntar. O Core lê essa chave. `aether list permissions` mostra `bloqueado nos Ajustes do macOS`, o JSON ganha `notices_blocked`, e o Settings explica abaixo do app.

- A resposta tem a idade da última vez em que o app foi usado. Mudar nos Ajustes com o app fechado só aparece ao abrir de novo.
- A permissão do Android não muda: para o app, avisar continua permitido, e nada aparece.
- Sem chave, ou com outro tipo, vale como não bloqueado. Provado com o Clock You num HOME descartável.

A [prova do launcher](evidencias/185/notices.swift) cobre aviso fixo, comum, retirado, solto e sem resposta. Ela achou um defeito: com a pergunta do macOS sem resposta, fechar o app prendia o launcher, porque o grupo de tarefas esperava por ela apesar do limite de 1 s. Corrigido.

```bash
xcrun swiftc -parse-as-library -warnings-as-errors src/platforms/macos/launcher_notices.swift tasks/evidencias/185/notices.swift -o "$TMPDIR/notices" && "$TMPDIR/notices"
```

Suíte: 1247 aprovados, 0 falhas e 20 ignorados (`run-20261223-121815.nOTp8dYC`). Settings: 11 aprovados.
