# AET-182 — Aplicativo de configurações dos apps Android no macOS

**Estado** · Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).

**Origem** · Decisão do mantenedor em 21/12/2026. A sessão QuickCore responde a `Activity.requestPermissions` com o estado atual, sem perguntar e sem conceder. O Fossify Gallery mostra "Go to Settings" e não há destino. O Ajustes do Sistema do Mac não conhece permissões Android por app. O mantenedor escolheu app em Rust, com aparência próxima dos apps do Mac. [ADR 095](../docs/decisions/decisoes.md#adr-095--configurações-dos-apps-android-e-registro-de-escolhas)

**Contratos relacionados** · [AET-169](169-quickcore-autoridade.md) (G7, permissões), [AET-172](172-navegacao-local.md), [AET-174](174-documentos-grants.md), [AET-178](178-captura-sensores.md), [AET-179](179-localizacao-mapas.md), [AET-180](180-segundo-plano.md), [AET-163](163-contrato-instalacoes.md).

## Donos

| Parte | Dono |
| --- | --- |
| Registro de escolhas, formato, trava e validação | [decisions.rs](../src/subsystems/android/permissions/decisions.rs) |
| Quais permissões de runtime cada app instalado pede | `Permissions` existente, consultado por [permission_choices.rs](../src/core/app/activity/visual/permission_choices.rs) |
| `aether list permissions` e `aether permission` | [permissions.rs](../src/interfaces/cli/permissions.rs) |
| Janela, categorias, busca e navegação | [interfaces/settings](../interfaces/settings) |

O app não lê nem grava arquivos do Aether. Tudo passa pela CLI, como em [Interfaces administrativas](../docs/architecture/interfaces.md). Assim a mesma operação existe em modo headless ([ADR 010](../docs/decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime)) e há um só validador.

## Tecnologia da interface

| Alternativa | Aparência nativa | Dependências e licença | Resultado |
| --- | --- | --- | --- |
| **AppKit por `objc2`** | Controles, barra lateral, menus, foco, VoiceOver e SF Symbols do próprio sistema | 13 crates externos, MIT, Apache-2.0, Zlib ou Unlicense. Binário de 0,7 MB | Escolhida |
| GPUI, já usado no Studio | Desenha os próprios controles. Imita, não herda | 630 pacotes no Cargo.lock do Studio, contra 20 aqui | Recusada aqui. Continua adequada ao Studio, que tem visual próprio |
| egui, iced ou Slint | Controles próprios | Pilha gráfica completa. Slint tem licença própria | Recusadas pela aparência |
| Tauri ou WebView | HTML imitando AppKit | WebKit e ponte JavaScript | Recusada pela aparência e pelo processo web |
| Swift, como o instalador | Nativa | Nenhuma | Fora da decisão do mantenedor |

Custo aceito: `define_class!` e chamadas de AppKit exigem `unsafe` pontual, com a invariante escrita em cada bloco. Dependências diretas: `objc2`, `objc2-foundation`, `objc2-app-kit`, `block2` e `dispatch2` (bindings), `serde_json` (saída da CLI, já usada nas interfaces). [Avisos](../THIRD_PARTY_NOTICES.md)

## Matriz de telas

| Item | Dado real hoje | Na primeira versão |
| --- | --- | --- |
| Network | Não. Sem estado publicado nem controle por app | Indisponível, com o motivo |
| Display | Zoom global do QuickCore em novas sessões interativas (AET-197) | 100%, 125%, 150% e 200% |
| Sound | Não. Sem controle de volume ou rota | Indisponível, com o motivo |
| Notifications | Sim, quem pede `POST_NOTIFICATIONS` e a escolha gravada | Lista de apps com escolha |
| General | Não. Idioma, data e teclado vêm do Mac | Indisponível, com o motivo |
| Apps | Sim. Nome, ícone, pacote, versão, SDK alvo, tamanho e permissões | Lista e página por app |
| Storage | Sim, desde a terceira parte. App e dados por `list installed` | App, dados e total |
| Privacy & Security | Sim. Permissões de runtime pedidas e escolhas gravadas | 15 categorias, mais Other Permissions quando houver |
| Accounts | Não. Sem AccountManager | Indisponível, com o motivo |
| Developer Options | Parcial. Ambientes de desenvolvimento | Lista e apaga ambientes, sem chave global de modo |
| About | Sim. Versão da CLI, referência Android 15 r1, macOS e número de apps | Fatos somente para leitura |

Diferenças deliberadas em relação ao desenho:

- "Last accessed" não aparece. O Aether não registra acessos. No lugar vão as permissões exatas que o app pede.
- "Limited access" aparece no menu de Photos and Videos, desabilitado. Depende de seletor e de concessão por item ([AET-174](174-documentos-grants.md)). "Edit Selection…" fica fora.
- "When an app is not set" explica o que acontece sem escolha: o Aether pergunta quando o app pede. Todos os arquivos e alarme exato só mudam aqui, como no Android. Substituiu em 22/12/2026 uma chave desabilitada que dizia que o Aether não mostra pedidos.
- "Android 15 runtime", pela referência do projeto.
- "Open apps keep what they already have" aparece em toda tela com escolha, com o que ainda não existe por trás dela.

As categorias seguem o `PermissionMapping.kt` do PermissionController, já que o manifesto da plataforma deixa o grupo indefinido. A tabela foi escrita por leitura e conhecimento do contrato, sem teste diferencial. Permissão fora da tabela aparece com o nome completo em Other Permissions.

## Registro de escolhas

Arquivo `permissions-v1` dentro de `~/Library/Application Support/Aether/Applications/<pacote>.aet/`, 0600, um por app:

```text
aether-permissions 1
package org.fossify.gallery
android.permission.READ_MEDIA_IMAGES allow
android.permission.READ_MEDIA_VIDEO deny
```

- Fica no container para sair junto na desinstalação e nunca passar para outra instalação do mesmo nome.
- Ausência é "nunca decidido", diferente de negado.
- Só é aceita a forma exata que o módulo grava. Ordem trocada, duplicata, outro pacote, valor desconhecido, permissão de arquivo aberta, link ou tamanho excessivo são erro, e o arquivo fica preservado.
- A gravação lê sob `flock` no diretório, muda todas as permissões pedidas ou nenhuma e troca o arquivo por renomeação.
- A CLI só aceita permissões de runtime que o APK instalado pede, pelo mesmo cálculo da sessão, depois de conferir o APK com o recibo.
- Permitir uma categoria não inclui acesso em segundo plano, que o Android pede à parte. Negar inclui.

## Ligação com o runtime

**Implementado: a escolha vale na próxima abertura (itens 1 e 2 da proposta).**

- `visual::open` carrega o registro do app instalado e o entrega a `regime::quickcore`. A abertura descartável de um APK não usa as escolhas da instalação.
- `Permissions::apply(app_id, &Decisions)` concede somente a interseção entre as permissões de runtime que o APK pede e `allow`. Negada e nunca decidida continuam sem concessão. Permissão de assinatura, não pedida ou desconhecida não muda.
- `checkPermission` e `requestPermissions` leem o mesmo `Permissions`, então a resposta sai sem mudança em `activity/authority`.
- Registro ilegível deixa tudo negado naquela sessão, com aviso no terminal. O app abre.
- Permitir só parte de um grupo é possível pela CLI, não pela janela, que grava a categoria inteira. Com `READ_MEDIA_*` permitidas e `ACCESS_MEDIA_LOCATION` não, o Gallery repete o pedido sem parar. O Android concede em silêncio o restante de um grupo já permitido, por contrato conhecido e sem teste diferencial. Resolver junto do aviso.
- Vale somente no QuickCore, único regime dos APKs externos. No SystemServer e no Hybrid quem decide é o PackageManager do convidado, e o registro não é lido.

**Plano da segunda parte (22 dez 2026).** O aviso não precisa de `display/*`: usa o canal privado entre o Core e a janela (`window_actions`), que já serve o idioma e os painéis de arquivo. Regras lidas no AOSP `android-15.0.0_r1` (`GrantPermissionsViewModel`, `PermissionMapping`, `*GrantBehavior`, `PermissionService`).

| Parte | Dono | Comportamento |
| --- | --- | --- |
| Pedido | `permissions/requests.rs` | Um aviso por grupo. Grupo já permitido concede o resto sem perguntar. Negada em definitivo, já concedida ou não pedida pelo APK não gera aviso |
| Duas negativas | `permissions/decisions.rs` | A primeira grava `deny-once` e o app pode pedir de novo. A segunda grava `deny`. "Não permitir" no Settings grava `deny` |
| Aviso | `window_actions.rs`, `android_window.swift` | Folha sobre a janela, com nome e ícone do app, "Permitir" e "Não permitir", sem botão padrão no Return. Espera a Activity que pediu aparecer. O worker convidado não desenha, não responde e não grava |
| Resposta | `authority/grants.rs` | `onRequestPermissionsResult` na Activity que pediu, depois da última resposta. Sem resposta, vale o estado atual e nada é gravado |
| Sessão viva | `authority/grants.rs` | `checkPermission` relê o registro quando a permissão de runtime ainda não vale. Permitir no Settings vale com o app aberto. Negar só vale na próxima abertura, porque o Android encerraria o processo |
| `permissionmgr` | `authority/grants.rs` | `shouldShowRequestPermissionRationale` e `checkPermission` do próprio pacote. O resto é recusado |
| Notificações | `facades/channels.rs` | `areNotificationsEnabled` segue `POST_NOTIFICATIONS`. A publicação segue para o launcher do app desde o build 118 ([AET-185](185-notificacoes-macos.md)) |
| Alarme exato | `permissions/requests.rs`, `facades/alarm.rs` | `SCHEDULE_EXACT_ALARM` é acesso especial: `checkPermission` continua negando e nunca há aviso. No alvo 33 ou acima começa desligado, no 31 e 32 ligado, como em `AlarmManagerService.hasScheduleExactAlarmInternal`. A escolha fica em "Alarms and Reminders". O broadcast de mudança de estado não é enviado |
| "Go to Settings" | `handoff.rs`, `android_window.swift` | `APPLICATION_DETAILS_SETTINGS` e `APP_NOTIFICATION_SETTINGS` do próprio app abrem `aether-settings://app/<pacote>` |

Controles negativos: permissão que o APK não pede, grupo negado em definitivo, janela que recusa, resposta malformada, Activity que saiu antes da resposta, registro danificado, pacote alheio em Settings e em `permissionmgr`.

**Conferido em sessão real, build 117.** Negar duas vezes e reabrir: saída 0 nas duas aberturas e nenhum aviso na segunda (activity-4ba46fa79a4803da125256c6f143657d, activity-6595317b970aabd98eddd71e638cb74f). Com o alarme exato permitido, o Clock You pula a tela que o pedia. No build 118, a notificação chega ao launcher ([AET-185](185-notificacoes-macos.md)).

**Falta.**

1. **Revogar com o app aberto.** Definir e provar o equivalente ao encerramento do processo.
2. **Segundo plano.** `ACCESS_BACKGROUND_LOCATION` e equivalentes não geram aviso. O Android manda o usuário para as configurações.
3. **Garantia real.** Uma concessão só vale para capacidade que o Aether oferece. Câmera, microfone e localização dependem de AET-178 e AET-179 e da permissão do macOS. Fotos, vídeos e contatos dependem de um provider, e notificações, de uma apresentação no Mac. O aviso diz isso.
4. **Voltar do Settings não refaz `onResume`.** O app só percebe a mudança quando consulta de novo.
5. **Alvo abaixo de 33.** O Android pergunta sobre notificações quando o app cria um canal. O Aether não pergunta.

**Questão fechada em 22/12/2026.** Não há chave "Ask the first time": o Android não tem equivalente global.

## Terceira parte · administração e matriz completa (22 dez. 2026)

Pedido do mantenedor em 22/12/2026. O Settings cobre o que o Core já oferece e a CLI continua equivalente. A janela só chama comandos, sem regra própria. Referências conferidas: as onze seções acima, os comandos de `aether`, os contratos do [Studio](163-contrato-instalacoes.md), as telas Apps, Storage, Notifications e Developer Options do Android 15 e os Ajustes do Sistema do macOS.

| Funcionalidade | Dono do contrato | Estado do contrato | No Settings antes | Persistência | Marco e aceite |
| --- | --- | --- | --- | --- | --- |
| Permissões por categoria e app | `permissions/decisions.rs`, `aether permission` | Pronto | Funcional | `permissions-v1` do app | M07, feito |
| Alarme exato | `permissions/requests.rs` | Pronto | Funcional | `permissions-v1` | M07, feito |
| Desinstalar | `visual/container.rs`, `aether uninstall` | Pronto, AET-163 | Ausente | Remoção transacional | M07, esta parte |
| Apagar dados do app | `visual/administration.rs`, `aether reset` | Pronto, AET-163 | Ausente | Volume novo | M07, esta parte |
| Tamanho real do app e dos dados | `aether list installed --json` | Pronto, AET-163 | Parcial, só o APK | Medido na leitura | M07, esta parte |
| Estado aberto e encerrar | `session_control`, `aether stop` | Pronto | Ausente | Não se aplica | M07, esta parte |
| Abrir o app | Launcher, AET-079 | Falta publicar o caminho | Ausente | Não se aplica | M07, campo `launcher` |
| Assinatura, instalação e última abertura | Manifesto do container | Pronto | Ausente | Manifesto e atributo | M07, esta parte |
| Ambientes de desenvolvimento: listar e apagar | `visual/environment.rs`, `aether env` | Pronto, falta JSON | Ausente | Pasta do ambiente | M07, `env list --json` |
| Modos Consumer, Developer e Automation | `core/app/policy.rs`, [AET-083](083-politica-de-modos.md) | Pronto, por operação | Só texto | `policy.json` do usuário | M07 mostra o que vale. Não há chave global: o modo vem do comando |
| Chaves de ferramentas e depuração | [AET-084](084-inventario-adb-flutter.md) | Falta autenticar a chave | Ausente | `policy.json` | Marco da AET-084. Aceite: revogar no Settings recusa a ferramenta na próxima conexão |
| Notificação do app no Mac | [AET-185](185-notificacoes-macos.md) | Pronto, banner sem prova | Só a permissão | macOS e `permissions-v1` | M07, com a AET-185 |
| Categorias de notificação | `facades/channels.rs` | Só na sessão | Ausente | Falta registro | M15, [AET-180](180-segundo-plano.md). Aceite: desligar um canal vale na próxima publicação e ao reabrir |
| Idioma por app | Mac, por processo | Idioma do Mac chega ao app | Indisponível | Falta registro | M07, avaliar depois desta parte. Aceite: o app reabre no idioma escolhido e o Mac não muda |
| Tamanho, densidade e tema | [AET-197](197-janela-que-cresce.md) | Tamanho e tema acompanham o Mac. Zoom persiste no Core | Display | aether display zoom [percentual] | Novas sessões do QuickCore |
| Volume e saída de som | [AET-173](173-reproducao-audio.md) | Inexistente | Indisponível | A definir | M08. Aceite: volume por app muda a sessão aberta |
| Fotos com seleção, documentos | [AET-174](174-documentos-grants.md) | Inexistente | Item desligado | Concessão por item | M09 |
| Rede por app | [AET-176](176-catalogos-rede.md) | Inexistente | Indisponível | A definir | M11. Aceite: bloquear um app impede conexão nova só dele |
| Câmera, microfone e sensores | [AET-178](178-captura-sensores.md) | Só a permissão | Escolha gravada, sem recurso | `permissions-v1` | Marco da AET-178 |
| Localização | [AET-179](179-localizacao-mapas.md) | Só a permissão | Escolha gravada, sem recurso | `permissions-v1` | Marco da AET-179 |
| Segundo plano | [AET-180](180-segundo-plano.md) | Inexistente | Ausente | A definir | M15 |
| Contas | [AET-201](201-contas-locais.md) | Pronto na CLI: `aether accounts list`, `remove`, `allowed` e `revoke`, com `--json` nas duas listas | Funcional: lista, remove, mostra os apps com acesso e retira | Cofre de contas | M07.5, feito em `0.23.48+206`. [Janela](evidencias/182/accounts-206.png), [teste](../interfaces/settings/tests/accounts.py). A nova pergunta depois da retirada tem teste no runtime e falta ver em um app com a tela desbloqueada |

**Regras desta parte**

- Toda perda de dados passa por prévia da CLI e por uma folha de confirmação com os tamanhos lidos naquele momento. Return não confirma e Esc cancela.
- Com o app aberto, apagar e desinstalar ficam desligados, e a CLI recusa do mesmo jeito se ele abrir no intervalo.
- Instalação incompleta aparece na lista e pode ser removida.
- `aether list installed --json` ganha `launcher`, caminho do `.app` ou `null`. Só acréscimo, versão 1.
- `aether env list --json` escreve `schema`, `name`, `files` e `bytes` por linha.
- Developer Options não liga nenhum modo. Mostra os ambientes e onde a autorização é declarada.

**Controles negativos.** App aberto, pacote que sumiu, resposta desconhecida da CLI, cancelamento sem mudança em disco, launcher de outro pacote, ambiente em uso, comando que falha.

### Ordem de Developer Options · pedido do mantenedor em 23/12/2026

1. **Android Developer Options.** Primeiro item da tela. Abre as opções de desenvolvedor do Android normal, para quem precisa testar. Aceite: cada opção mostrada muda o runtime de verdade. A que não tiver suporte aparece desligada, com o motivo.
2. **Motor.** Primeira opção própria do Aether. Escolhe o motor dos apps, com o QuickCore como padrão. Aceite: a escolha persiste, vale na próxima abertura e tem comando equivalente na CLI.
3. Ambientes e o que já existe na tela.

A opção de assinatura do microG ([ADR 104](../docs/decisions/decisoes.md)) fica em aba própria, com o aviso grande, fora de Developer Options. Marco: M07.5, junto do microG.

## Subtarefas

- [x] Registro de escolhas em módulo próprio, com controles negativos
- [x] `aether list permissions [--json [--icons]]` e `aether permission <allow|deny|reset>`
- [x] Janela com barra lateral, busca, voltar e avançar, claro e escuro
- [x] Privacy & Security por categoria e por app, com escolha persistida
- [x] Escolhas aplicadas na abertura do app no QuickCore
- [x] Aviso de permitir ou negar e resposta ao app, provados com o Fossify Clock
- [x] Negar duas vezes, reabertura e "Go to Settings" em app real
- [x] Alarme exato como acesso especial
- [x] Desinstalar, apagar dados e encerrar pela janela
- [x] Abrir o app pelo botão da janela, com o launcher real. Em 23/12/2026 a Calculator instalada abriu pelo LaunchServices, mostrou a janela e fechou pelo botão, sem processo restante e com os dados iguais. [open_installed.py](evidencias/182/open_installed.py), `run-20261223-080528.FB2NJ4YY`
- [x] Armazenamento real por app
- [x] Ambientes em Developer Options
- [x] Revogação com o app aberto. O Android encerra o processo. A janela pergunta antes, "Later" mantém o app aberto e "Close App" encerra a sessão com código 0. Provado em 22/12/2026 com o Fossify Clock por `interfaces/settings/tests/manage.py`

- [ ] Android Developer Options no topo de Developer Options (M07.5)
- [ ] Escolha do motor, com o QuickCore como padrão (M07.5). **Bloqueada em 27/12/2026.** SystemServer e Hybrid recusam todo APK externo (`check_regime`), então a escolha faria os apps instalados pararem de abrir. Developer Options mostra o motor em uso e o motivo. A escolha entra quando um segundo motor abrir apps instalados
- [x] Aba própria da opção de assinatura do microG, com o aviso sempre visível ([tela](evidencias/182/microg-208.png), `0.23.50+208`, ADR 104). Estado que não pôde ser lido não aparece como desligado

**Passaram ao marco responsável em 23/12/2026.** Limited access com seleção de itens depende do seletor e da concessão por item, na [AET-174](174-documentos-grants.md) (M09). A distribuição do app fora do checkout está na [AET-184](184-instalador-publico.md).

## Critérios e controles negativos

| Critério | Prova |
| --- | --- |
| Escolha persiste e volta igual | `decisions::tests`, `gui.py` com processo novo |
| Registro alterado não vira concessão nem lista vazia | `altered_records_are_refused_and_preserved`, `gui.py` com o arquivo danificado |
| Arquivo aberto a outros, link simbólico e hard link recusados | `a_record_the_user_does_not_own_alone_is_refused` |
| Escritas concorrentes não perdem escolha | `concurrent_writers_lose_no_choice` |
| Permissão não pedida, app ausente, APK alterado e nome com caminho recusados pela CLI | [Sessão da CLI](evidencias/182/cli.txt) |
| CLI indisponível não mostra apps | `gui.py` com `/usr/bin/false` |
| Resposta desconhecida da CLI é erro | `an_answer_it_does_not_understand_is_an_error` |

## Uso

```sh
cargo build --release --locked --features keystore
interfaces/settings/bundle.sh
open "target/settings.noindex/Aether Settings.app"

cargo test --manifest-path interfaces/settings/Cargo.toml --target-dir target
cargo test --lib --features keystore -- permissions
python3 interfaces/settings/tests/gui.py <saída> <apk>...
python3 tasks/evidencias/182/link.py target/release/aether <gallery.apk> 3 <permissão>...
```

## Resultado

### Administração pela janela · 22 dez. 2026

[manage.py](../interfaces/settings/tests/manage.py) dirige a janela real contra a CLI real e o Fossify Clock instalado em HOME privado. Saída 0.

| Caso | Observado |
| --- | --- |
| Pedir para apagar e cancelar | Os dados continuam iguais, arquivo por arquivo contado |
| App aberto | Apagar e desinstalar desligados. `aether uninstall --yes` também recusa, código 3 |
| Encerrar pela janela | A sessão termina com código 0 e a tela volta a "Not open" |
| Apagar dados | O volume muda e o app continua instalado |
| Apagar o ambiente `bench` | Some da lista, e os apps instalados ficam |
| Desinstalar | O pacote sai do contrato e o launcher sai do disco |

Telas: [gerenciar](evidencias/182/telas/manage.png), [confirmação](evidencias/182/telas/clear.png), [aberto](evidencias/182/telas/open.png), [ambientes](evidencias/182/telas/developer.png), [armazenamento](evidencias/182/telas/storage.png). A folha de confirmação não aparece na foto, que é só da janela principal. O texto dela foi lido pelo roteiro. O botão Open não foi clicado: falta a prova com o launcher real. 11 testes unitários do Settings e Clippy limpos.


**22/12/2026, aviso dentro do app, sobre d189a445 (build 112).**

- Fossify Clock real, em HOME temporário, com a CLI de auditoria e [roteiro](evidencias/182/clock.script): iniciar o cronômetro pede `POST_NOTIFICATIONS`, a folha aparece, a resposta "Permitir" volta ao app como 1 de 1 e o [cronômetro anda](evidencias/182/telas/clock-running.png) (1,7 s e depois 3,3 s). Sem falha fatal. [Saída](evidencias/182/clock-allow.txt).
- Biblioteca com `keystore`: 972 aprovados e 22 ignorados. Clippy com `-D warnings` limpo com `keystore`, incluindo testes. Os controles negativos do plano estão em testes unitários.
- Repetidos quando o diálogo do macOS que bloqueava o foco saiu da frente, todos sem falha fatal. [Saída](evidencias/182/flows.txt).

  | Fluxo no app real | Observado |
  | --- | --- |
  | [Permitir e reabrir](evidencias/182/clock-again.script) | Um aviso na primeira abertura, nenhum na segunda, que começa com 1 permissão concedida |
  | [Negar duas vezes e reabrir](evidencias/182/clock-deny.script) | Dois avisos na primeira abertura, nenhum na segunda. O app mostra o [diálogo dele](evidencias/182/telas/clock-denied.png) |
  | ["Grant Permission" do Fossify](evidencias/182/clock-settings.script) | `APP_NOTIFICATION_SETTINGS` resolve para o Aether Settings |
  | [Clock You pede alarme](evidencias/182/clockyou-alarm.script) | `REQUEST_SCHEDULE_EXACT_ALARM` resolve para o Aether Settings |
  | [Clock You com alarme permitido](evidencias/182/clockyou-allowed.script) | Não [pede](evidencias/182/telas/clockyou-alarm-asks.png) mais o alarme e [segue para notificações](evidencias/182/telas/clockyou-alarm-allowed.png) |

- **Não verificado:** a folha vista por uma pessoa (a auditoria responde sozinha em 0,25 s), a janela do Settings aberta a partir do app (a auditoria só resolve o endereço), permitir no Settings com um app real aberto e um alarme que dispara.
- O build sem `keystore` não compila em d189a445, por `package/manifest.rs` e `properties/mod.rs`, que esta entrega não altera.
- M00 e regressão integral não rodaram (ADR 075).

**21/12/2026, ligação com a sessão, sobre 1674d9b0 (build 109).**

- [link.py](evidencias/182/link.py) abre o Gallery em quatro instalações novas, em HOME temporário, com o Mac sem uso e uma janela por vez. [Saída](evidencias/182/link.txt).

  | Escolha gravada | Concedidas | O que o app fez |
  | --- | --- | --- |
  | Nenhuma | 0 | Pediu três permissões, recebeu 0 de 3 |
  | Negar | 0 | Pediu três permissões, recebeu 0 de 3 |
  | Permitir, com registro danificado | 0 | Aviso no terminal, recebeu 0 de 3 |
  | Permitir a categoria | 4 | Não pediu. Consultou o provider `media`, recusado, e seguiu aberto |

- Nenhum caso teve falha fatal nos logs. Permitir não mostra fotos, porque a sessão não tem provider de mídia.
- Uma tentativa anterior sem escolha saiu com 1 no encerramento, com perda de foco e quadro em trânsito no apresentador. Não se repetiu. Informada à sessão da AET-172.
- Biblioteca com `keystore`, filtro `permissions handoff permission_request container`: 19 aprovados e 1 ignorado, que depende de referência externa. `gui.py --hidden` aprovado com nove APKs. Formatação e Clippy com `-D warnings` limpos. As fotos em `telas/` são da primeira versão e ainda mostram o aviso antigo.
- M00 e regressão integral não rodaram (ADR 075).
- A pedido do mantenedor, `Aether Settings.app` (build 109) foi instalado em `/Applications/Aether`. Abriu e a sua CLI listou os apps instalados, sem alterar nenhum. A cópia usa a CLI compilada no worktree `aether-settings-2cf864` e depende dele. Os launchers dos apps usam a CLI da pasta principal, ainda sem a ligação, então `bundle.sh` marca pacotes gerados em worktree e a janela mostra "Not in effect yet". Depois de integrar na `main`, compilar a CLI lá, rodar `bundle.sh` e substituir a cópia.

**Primeira versão**

**21/12/2026, sobre a1d2a3e4 e a82fdd26 (build 108), macOS 27.0, rustc 1.100.1.**

- Biblioteca com `keystore`, filtro `permissions package::icon app_launcher container`: 18/18. App: 9/9. `cargo fmt --check` limpo e Clippy com `-D warnings` limpo no app e na biblioteca com `keystore`, incluindo testes.
- [CLI](evidencias/182/cli.txt) em HOME privado: quatro pedidos inválidos, registro alterado e APK alterado recusados, sem mudar o registro.
- [gui.py](../interfaces/settings/tests/gui.py) com a CLI real e cópias de nove APKs reais: escolher, gravar, reabrir em outro processo pelo endereço `aether-settings://`, registro danificado, voltar e avançar, busca, seis seções indisponíveis e CLI ausente. Aprovado com a janela na tela e em modo oculto. O bundle assinado também abriu e ficou em execução.
- Telas em [claro](evidencias/182/telas/photos-light.png) e [escuro](evidencias/182/telas/photos-dark.png), [categorias](evidencias/182/telas/privacy.png), [app](evidencias/182/telas/app-system.png), [notificações](evidencias/182/telas/notifications.png) e [lista de apps](evidencias/182/telas/apps.png), comparadas com o desenho do mantenedor. São fotos da janela real, em segundo plano, por isso os botões da janela aparecem cinza.
- Nenhuma instalação pessoal foi alterada. Os APKs instalados foram apenas lidos e copiados.

O leitor de ícones passou a aceitar ícone adaptativo com fundo vetorial, usado pelo Gallery e pelo Calendar do Fossify, que antes ficavam sem ícone. Efeito colateral conhecido: reinstalar um desses apps cria um segundo launcher, com sufixo, porque o instalador não substitui um launcher de aparência diferente.

O número global de build não foi incrementado. O `Cargo.toml` da raiz está em mudança na sessão do M07, que deve incrementá-lo ao integrar esta entrega (ADR 078). A M00 e a regressão integral não rodaram e ficam para o encerramento da tarefa (ADR 075).

**Observações para outras tarefas**

- O perfil publicado não contém o `platform.xml` da plataforma, e nenhum pedido implícito dele aparece. Hipótese, sem conferência na fonte: apps com alvo abaixo de 33 que pedem `READ_EXTERNAL_STORAGE`, como o Music (alvo 25), deveriam receber também as permissões `READ_MEDIA_*` na API 35. O app mostra o que a sessão calcula hoje. Dono provável: AET-169, G7.
- `cargo build` sem a feature `keystore` não compila na base: `icon.rs` usa `resource_table`, que só existe com a feature ou em teste.
