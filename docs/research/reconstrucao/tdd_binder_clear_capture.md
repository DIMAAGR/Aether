# AET-245 · Veto da captura Binder para Parcel privado

[Triagem das rotas e riscos](triagem_captura_binder_f8e8.md). A implementação proposta limita-se a `src/subsystems/android/binder/domain/request.rs`, métodos send_call e send_reply. Em `context_transport/endpoint.rs:434–490` o único chamador de produção cria um Caller novo com capture None, inclusive em reentrada. O frame de entrada guarda o Caller do pedido para a resposta. A marca `parcel.clear` vem do decodificador, que também trata o caso de resposta sem flag Linux. Não reinterpretar o conteúdo para inferir sigilo.

O veto antes de `capture.request` mantém None e não deixa ID para a resposta, mesmo que a resposta seja comum. Quando o pedido é comum e a resposta privada, o ID do pedido já foi consumido, a resposta é omitida e o ID não é reaproveitado. Não criar retenção, fila ou tabela global e não alterar referências, escopo de locks, bytes, flags ou direitos. Preservar a posição do registro normal em relação a transfer e post e a formatação para consumidores de laboratório.

## Pilotos planejados

`tests.reconstrucao.binder_clear_capture.BinderClearCapture`. Instrumentar a entrada de request e reply, descriptor do Reader, list, hex, emissão em dublê privado e contagem de alocações no trecho de captura. Usar somente dados sintéticos com interface de teste, sem arquivos do convidado, sessão ou ambiente de captura. Dublês de transporte medem transferência e postagem, sem testar Binder real ou direitos do host. Verificar também que o Caller de produção inicia sem associação.

- R245-BCC1 `test_private_call`. Pedido selecionável marcado privado, resposta comum. Nenhuma entrada no observador em ambos os sentidos, sem reserva. O próximo pedido público recebe o primeiro ID.
- R245-BCC2 `test_private_reply`. Pedido comum, resposta privada. Somente um registro e uma reserva. O par seguinte usa o próximo ID, sem reutilização.
- R245-BCC3 `test_budget`. Uma seleção quase esgotada e chamada privada antes da última chamada admissível. Nenhum uso indevido do último ID. Sem captura, nenhum trabalho adicional de observação.

Esses testes não alteram o tratamento de mensagens comuns sem marca, de pedidos sem resposta ou o pior caso de custo de captura explícita do laboratório. Não há opção de configuração nova ou mudança da API Android.

## Execução focal, 29/12/2026

macOS 27.0, rustc 1.100.1 em edição 2024, diretório temporário privado. Um processo de teste e um seletor por vez. Substituir MÉTODO pelo nome acima.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.binder_clear_capture.BinderClearCapture.MÉTODO
```

| Piloto | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| BCC1 | `071843.EqPcEsI7` | `071916.wb6QN7xy` | `071930.4Z48S13u` |
| BCC2 | `071844.2S2PsVgZ` | `071923.ntPsL92L` | `071931.ZxGS2nRg` |
| BCC3 | `071845.L4TThNp5` | `071923.VRBRYdKv` | `071931.uoGTGZ9B` |

Primeiro diagnóstico BCC1 `071824.eDjGcVEC` já falhou com visitas indevidas. Ao alinhar mutabilidade da política no dublê, faltou ajustar Fn para FnMut, E0596 em `071834.O0jT0aaQ`, `071835.0etDmszT`, `071836.cPE5bAHx`. Corrigida a montagem antes dos Reds da tabela. Em todos os Reds houve uma chamada de captura por sentido e uma construção de lista e hexadecimal por sentido. A resposta sem privacidade própria também era associada ao pedido privado.

Green. Acrescentada a condição de exclusão do Parcel marcado nas duas decisões existentes. A primeira leitura da alocação em `071854.UW8yFY39`, `071859.sb1c3vlk` e `071902.LnBwCOmO` incluiu a transferência, locks e post dos dublês, com duas alocações na chamada e uma na resposta apesar dos seis contadores de captura zerados. Reposicionado o medidor no intervalo da decisão de captura conforme o escopo do plano. Os testes ainda exercitam o trecho subsequente real de transferência e postagem com dublês, incluindo integridade dos bytes e flags, remetente e correlação da resposta. Não se atribui custo zero ao transporte. O dublê de saída avalia os argumentos de formatação, incluindo hex e list, mas descarta o texto sem escrevê-lo no sistema.

Refactor. Documentadas separadamente a associação por Caller e a privacidade independente da resposta. Calibração positiva do medidor no pedido e resposta públicos. Zero entrada, leitura de descriptor, formatação, emissão e alocação na decisão vetada. O primeiro ID continuou disponível após pedido privado. O último ID, 512, permaneceu atribuível à próxima chamada pública com resposta. Após esgotamento não houve decodificação nem alocação. Não foram alterados formato, autorização, disposição de descritores ou limpeza do transporte. A reversão dos dois vetos voltaria a copiar dados privados. O resultado não comprova privacidade de campos comuns sem a marca nem substitui fase 4.
