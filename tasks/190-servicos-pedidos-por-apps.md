# AET-190 — Serviços do sistema que apps comuns pedem

**Marco:** M07 · **Estado:** Concluída · **Depende de:** AET-172 · **Destrava:** AET-154, AET-070

## Problema

Um app recebe `null` quando pede um serviço que o Aether não tem, e quase nenhum app confere isso. O resultado é uma queda só quando a pessoa chega naquela tela. Pior: pedir o `SensorManager` prendia a thread por até seis minutos, porque o código nativo espera o `sensorservice`.

## Como se mede

A [Services Probe](../tests/fixtures/services-probe/src/org/example/services/ServicesProbe.java) pede todos os serviços que `Context` nomeia e faz uma chamada inofensiva aos que apps comuns usam. São 255 linhas. O mesmo APK roda no Android de referência e no Aether, sem janela.

## Plano

| Parte | Contrato | Onde |
| --- | --- | --- |
| 1 | `sensorservice` com lista vazia | `facades/sensors.rs` |
| 2 | Recursos que o Mac não oferece ao app, com a resposta que o r1 dá a um aparelho sem eles: contas, bloqueio de tela, bateria, administração, restrições, localização, papéis, busca, USB, papel de parede e biometria | Tabela em `facades/absent.rs` |
| 3 | Dados que hoje saem errados em silêncio: memória, processos, telas, perfis e recursos do aparelho | Autoridade da Activity, de telas e de pacotes |
| 4 | `ANDROID_ID` por instalação | Provedor de Settings |

**Regra da tabela.** Só entram respostas constantes que um aparelho real pode dar. Nenhuma anuncia recurso que não existe. Um código fora da tabela continua como transação desconhecida.

**Alternativa descartada.** Um serviço vazio que aceita qualquer código. Esconderia as lacunas que esta prova mostra.

**Riscos.** Mais registros na abertura, medidos antes e depois. **Reversão.** Remover a linha da tabela.

**Fora daqui.** Áudio e mídia (M08), Wi-Fi, telefonia, downloads, `LauncherApps`, calendário e contatos do sistema.

## Critérios de conclusão

- [x] Nenhum serviço da prova prende a thread nem encerra o app.
- [x] Partes 1 a 4 iguais ao Android ou com a divergência declarada.
- [x] Respostas negativas cobertas por teste: outro usuário, código desconhecido e parcela malformada.
- [x] Custo na abertura medido.
- [x] Clippy e suíte sem falhas.

## Resultado · 22/12/2026

Respostas dos dois sistemas em [evidencias/190](evidencias/190/), refeitas depois da [AET-191](191-informacoes-do-proprio-pacote.md), que acrescentou linhas. A tabela traz a contagem da AET-190. Antes, a prova travava no `sensor` e não terminava.

| Perguntas | Iguais ao Android |
| --- | ---: |
| 142 pedidos de serviço | 93 |
| 113 chamadas a serviços | 88 |

**O que passou a funcionar**

| Contrato | Antes | Agora |
| --- | --- | --- |
| `SensorManager` | Prendia a thread por até seis minutos | Nenhum sensor |
| Contas, bloqueio de tela, bateria, administração, restrições, localização, busca, USB, papel de parede, biometria e papéis | `null` | Resposta de aparelho sem o recurso |
| `ANDROID_ID` | `UnsupportedOperationException` | 16 dígitos por instalação |
| `getMemoryInfo` | Zero de memória livre | Memória do Mac e a pressão que o macOS informa |
| `getRunningAppProcesses` | Lista vazia | O próprio processo |
| `getDisplays` | Nenhuma tela | A tela da sessão |
| `getUserProfiles` | Nenhum | O usuário 0 |
| `ACTION_BATTERY_CHANGED` | `null` | Bateria cheia, na tomada |
| Lista de teclados | `NullPointerException` | Vazia |

- **`ANDROID_ID`.** Sai por SHA-256 da identidade aleatória do volume de dados e do nome do pacote. Atualizar o Aether não muda. Redefinir ou reinstalar o app gera outro. O app não consegue chegar à identidade do volume por ele.
- **Bateria.** Valor fixo, coerente com o `PowerManager` da sessão. Não é a bateria do MacBook.
- **Custo.** OpenCalculator até a primeira janela, 14 aberturas de cada em ordem alternada: 1516 ms com os serviços e 1707 ms sem. A diferença é ruído, então não há custo visível nem ganho a declarar.
- **Suíte.** 1197 aprovados, 0 falhas e 19 ignorados (`run-20261222-205152.aUbtpzRb`). Os 14 apps do marco abriram com a tela bloqueada, sem erro fatal e sem pedir serviço ausente. Isso não os aprova.

**Divergências que ficam**

| Contrato | Aether | Situação |
| --- | --- | --- |
| 46 serviços presentes só no Android | `null` ou exceção | Nenhum pedido pelos 14 apps na abertura. Inclui Wi-Fi, `performance_hint` e `media_router` |
| Áudio, toque e provedor de mídia | Sem saída, `null` | M08 |
| Papel de navegador, papel de parede, widgets e tela de toque | Não existem | De propósito: o Mac não os oferece ao app |
| Biometria, impressão digital e vibração sem a permissão | Responde em vez de `SecurityException` | A permissão não é conferida |
| `LauncherApps`, `DownloadManager` e `getAppTasks` | Exceção ou vazio | Aberto |
| Calendário e contatos do sistema | `null` em vez de `SecurityException` | Os provedores não existem |
| Abrir intenção sem destino em `Application.onCreate` | `IllegalStateException` | Antes da primeira janela a sessão não abre outra tela |

## Pedidos do AnkiDroid (0.23.68+226)

| Contrato | Antes | Agora |
| --- | --- | --- |
| `MimeTypeMap`, `URLConnection.guessContentTypeFromName` | Só os poucos tipos do libcore. `.css` era desconhecido para qualquer app | A tabela do Android, instalada como em `RuntimeInit.preForkInit` |
| `KeyCharacterMap.deviceHasKey` | Exceção que fechava o app | As teclas que a janela de fato envia |
| `intent-filter` sem ação | A Activity era recusada | Ignorado, como no r1 |
| Consulta de serviço com `MATCH_DEFAULT_ONLY` | Recusada | Exige a categoria `DEFAULT` |
| `startActivityIfNeeded` | Recusado | Aceito. Abrir a mesma tela que já está no topo ainda é recusado |

**Diferença conhecida.** O emulador anuncia um teclado físico completo e responderia sim a mais teclas. Não comparado.

## Pedidos do Saber (0.23.69+227)

Saber 1.37.1, da F-Droid, no laboratório. É Flutter.

| Pedido | Antes | Agora |
| --- | --- | --- |
| `/sys/devices/system/cpu/online`, `possible` e `present` | Não existiam. O Bionic respondia 1 processador para **todos** os apps, e `sched_getaffinity` respondia 8 | A lista do kernel, com a mesma contagem das duas formas |
| `/proc/self/statm` | Não existia | Tamanho, residente e páginas de arquivo |
| `mprotect` executável sobre a cópia de uma página de código | `EACCES`, o app abortava | Aceito só para cópia fiel de código já admitido ([ADR 121](../docs/decisions/decisoes.md#adr-121--cópia-fiel-de-código-já-admitido-pode-executar)) |

O laço sem fim vinha do primeiro: a biblioteca usa "processadores menos um" como número de trabalhadores, e dava zero.

**Verificado.** Início, abas, criar nota, desenhar, salvar, reabrir com a nota e a miniatura. `rc=0`, sem falha fatal. Testes: `processor_lists_follow_the_kernel_format`, `a_copy_runs_only_when_it_is_code_already_admitted` (cópia inteira, começo da página, byte trocado, código depois do fim, início deslocado, página vazia, código ainda não admitido e pedido de escrita com execução).

**Aberto.** `AndroidKeyStore` não existe na sessão: o app registra o erro ao ler os dados de login guardados e segue. Sem ele não há sincronização. Exportar PDF e imagem, temas, idioma e importar não foram testados. O efeito da contagem de processadores em memória e abertura dos outros apps não foi medido. Sem comparação com o Android de referência.
