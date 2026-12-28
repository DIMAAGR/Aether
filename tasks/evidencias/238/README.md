# Evidência da AET-238 e da AET-239

Laboratório, 28/12/2026, 0.23.63+221, build `counter-audit`, conta de teste do mantenedor. As fotos e os logs das sessões da loja foram apagados, porque podem conter dados da conta.

## Instalação pela Play Store original

Roteiro: abrir a loja, buscar, abrir a página do Calculator ++ (4,6 MB, gratuito) e tocar em "Install". O roteiro não pode clicar no Aether Installer, então a confirmação foi feita pela CLI com `aether install --yes` sobre os arquivos que a loja entregou.

| Etapa | Resultado observado |
| --- | --- |
| Pedido de download | `DOWNLOADING` cerca de 1 s depois do toque |
| APK entregue | 6.252.567 bytes, assinatura v2 conferida na instalação |
| Resultado na loja | `INSTALLED`, com o botão "Uninstall" na página |
| App instalado | abre na tela inicial dele |

Uma execução completa com esse resultado. As tentativas anteriores falharam e mostraram cada contrato abaixo.

## O que faltava

| Sintoma | Contrato do Android 15 r1 | Correção |
| --- | --- | --- |
| A loja não pedia o download | `JobScheduler` recusava todo trabalho | AET-239, ADR 118 |
| Queda ao abrir | Serviço `rollback` ausente | O serviço existe e recusa por permissão |
| Queda ao abrir | `StorageStats` nulo | Tamanho do próprio app e, para a loja, só do código dos outros |
| Queda ao gravar um ajuste | Nome que o Android não conhece | Guardado só para a loja, até fechar a sessão |
| "malformed request" | Ícone dentro de `SessionParams` e de `updateSessionAppIcon` | Leitura no formato de r1, inclusive o campo do gainmap |
| A cópia não começava | `openWrite` entrega um `FileBridge` | Socket cujo outro lado grava o arquivo no Aether |
| Erro 976 | Loja autorizada só recebe o resultado final | Sem `STATUS_PENDING_USER_ACTION` para quem tem o papel |
| A loja não sabia do fim | `PACKAGE_ADDED` e `onSessionFinished` | A sessão acompanha a pasta de apps enquanto alguém espera |

O `FileBridge` também fecha uma brecha: o app nunca tem o arquivo, então não o altera depois da conferência. Confirmar a sessão com a escrita aberta é recusado.

## Limites

- Atualização e desinstalação pela loja não foram tentadas.
- O clique real no Aether Installer e o cancelamento por ele não foram exercitados. Há teste de unidade para os dois fins da sessão.
- A loja mostra "Uninstall" e não mostra "Open".
- Um app removido que a sessão nunca consultou não gera `PACKAGE_REMOVED`.
- Sem comparação com um Android de referência.
- A loja agendou uma atualização automática do Google Play Services. Ela não rodou. Se rodar, a assinatura é diferente da do microG e a instalação deve ser recusada, o que não foi testado.
- CPU não foi medida na comparação abaixo.

## Custo na abertura

Builds 220 e 221 alternadas, 6 aberturas de cada por app, mesmo laboratório. Mediana e faixa em segundos até o app visível, e memória mediana do processo.

| App | 220 | 221 | Memória 220 → 221 |
| --- | --- | --- | --- |
| Fossify Calculator | 2,48 (2,32–2,76) | 2,62 (2,36–3,08) | 376 → 370 MiB |
| Fossify Notes | 2,48 (2,35–2,66) | 2,45 (2,33–2,74) | 374 → 372 MiB |
| Fossify Clock | 2,88 (2,60–3,42) | 2,68 (2,58–4,09) | 370 → 380 MiB |
| AntennaPod | 3,34 (3,13–3,56) | 3,24 (3,03–4,73) | 412 → 418 MiB |
| VLC | 3,48 (3,30–4,01) | 3,50 (3,33–4,05) | 531 → 533 MiB |

As diferenças ficam dentro da variação de cada build. As 60 aberturas terminaram sem erro.
