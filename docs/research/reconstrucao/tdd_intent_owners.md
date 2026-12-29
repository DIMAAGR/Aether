# AET-249 · Fronteiras de Zygote, Intent e vold

Plano anterior ao corte na árvore e8b1e115. Ver [fila e grafo](fila_servicos_e8b1.md) linhas 773, 654 e 749. Reservados apenas os novos pilotos e esta nota até a autorização para executar e editar. Cada cenário em tests/reconstrucao/intent_owners.py usa selecao.pilot em diretório privado, dados fictícios, sem imagem, rede, Binder ou processo Android. As primeiras três provas exercitam o comportamento real tanto na origem quanto no destino e então exigem a redistribuição física, com módulos declarados e responsabilidades explícitas. O Red esperado dessas três é de organização. O quarto é de custo.

| ID | Método de IntentOwners | Hipótese e controle |
|---|---|---|
| R249-IOW1 | test_zygote | AND-772. Framing e perfis em profile, protocolo e conexão em channel. Socket privado com resposta de controle pré-carregada. Perfil recusado não consome o controle. A primeira resposta de boot deve usá-lo e emitir só o quadro de reconhecimento. Segundo worker recusado. Interrupção durante quadro incompleto. |
| R249-IOW2 | test_intent | AND-653. Codec com dados para entrega privada e ações para decisão de saída. Preencher sem substituir pacote, URI ou MIME já vinculados. Verificar bytes reemitidos, posições de objetos, concessão ausente, SVG, limites de URI e truncamento. A permissão de uma autoridade sobre um arquivo não é concedida por filled. |
| R249-IOW3 | test_vold | AND-748. Aquisição e transições em session, despacho em endpoint. Provar as duas barreiras e o número de callbacks com pares Unix privados, marcador antecipado, EOF antes, durante e depois do preparo e reset repetido. Não confundir o ensaio de aquisição com prova de remontagem. |
| R249-IOW4 | test_disabled_changes | Contagem de alocação e crescimento no verificador real isolado. Comparar 1 e 512 IDs para as mesmas strings retidas. Negativos por posição, duplicação, ordem, forma, overflow e limite. Preservar Vec e a ordem dos erros. |

Manter o nome e os auxiliares de cada suíte e a superfície do pai. Em vold deixar o auxiliar de teste no mesmo escopo, com a visibilidade necessária para alcançar acquire. Em Intent preservar read_private, que depende de read_fields, none e Reader. Em Zygote preservar a referência qualificada a admission fora de tests e as constantes das duas suítes. A otimização isolada proposta só remove a formatação transitória por ID. O parse u64 exige algarismos decimais, exceto pelo sinal positivo facultativo. Exigir primeiro byte entre 1 e 9, como em probe, rejeita sinal e zeros à esquerda. Crescimento da lista não deve causar mais alocações dentro do verificador, excetuadas as cópias constantes do vetor de saída. Não alterar escolha de perfil ou diagnóstico.

Montagens a coordenar na árvore consolidada em tests/reconstrucao. Ajustar apenas rotas e cortes em account_choice, android_inputs, authority_services, handoff, jobs_broadcasts, custo_pacote e volume_calls, preservando asserções. Repetir individualmente seletores afetados após Green. Verificação de catálogo, índices, matriz global e Cargo ficam com a coordenação. Reversão por origem, seus filhos e as âncoras correspondentes, sem reverter trabalho paralelo.

## Corte confirmado em 08662da8

Os controles usam macOS 27.0, rustc 1.100.1, edição 2024 e Python 3.11.6. Comando por seletor a partir da raiz, substituindo CASO por intent_owners.IntentOwners e seu método, ou pelo seletor da tabela de repetição.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 env PYTHONDONTWRITEBYTECODE=1 python3 -m unittest "tests.reconstrucao.$CASO"
```

Cada identificador abaixo está sob o prefixo local `run-20261229-`. Um caso por processo em série, sem Cargo. A vaga foi devolvida entre os ciclos. A consulta inicial de disco e memória indicou 2,6 GiB e 40% livres. Cada execução exigiu mais de 2 GiB, mais de 25% livres e ausência de Cargo.

| ID | Red válido | Green | Refactor |
|---|---|---|---|
|IOW1|051917.Zr2iR1a1|052125.m23lIliV|052152.8hvyc4JJ|
|IOW2|052005.yJA5twKH|052127.Ixbr4711|052153.jCtRxKkO|
|IOW3|052009.JXaWnXSk|052128.5mE5p8H6|052154.5STxWm9t|
|IOW4|051921.4KY26VEP|052128.HPRvsS4S|052155.FSqyvn8q|

Antes de qualquer edição de produto, duas montagens precisaram correção. Em 051920.Dys6opXD faltava TYPE_FD no dublê de crate. Reusado METER já empregado no piloto de Bundle. Em 051920.UhnDSoMm, fechar o par inteiro antes de instalar timeout produziu InvalidInput antes de examinar o marcador. Usar shutdown da escrita entrega o EOF necessário e conserva a outra metade viva. Os dois ensaios não contam como Red. Com a montagem corrigida IOW1–3 chegaram à asserção de arquivo plano e falharam ali. IOW4 falhou no custo, 5 alocações para um ID e 516 para 512. Não houve crescimento do vetor durante a medição. Green e Refactor concluíram com oito recibos de um caso cada, código zero, sem fatalidade nos logs.

* Zygote conserva Connection no pai. profile contém command, probe, without_disabled_changes e system_ui. channel implementa exchange, serve, open e drop. O único ajuste de algoritmo foi verificar o primeiro dígito após parse e ordem no lugar de formatar cada ID. Permanecem quatro alocações para as duas listas do ensaio, referentes ao vetor resultante e três strings da fixture. Não há estimativa de latência. IOW1 observou apenas um quadro de boot, inclusive após recusa, consulta de ABI e cancelamento durante comando parcial. O catálogo de apps do dublê é vazio, o piloto probe complementar mantém os positivos sintéticos.
* Intent conserva os dois tipos e read_private na fachada. O codec trata leitura, preenchimento, clips e escrita. Em actions, only_shown e content_uri ficam junto dos únicos consumidores, com asks_own_settings, chosen_callback, install_apk_uri e host_request. A URI alheia pode compor um pedido pendente sem substituir o pacote original. Essa composição não autoriza saída ao host. A atividade recusou 4096 bytes e a via pendente preservou os dois comprimentos. Não houve objeto na fixture, de modo que o oráculo de offsets foi o vetor vazio e nenhuma autorização de nó.
* Vold mantém inventário, solicitação local, InternalStorage e test_session no pai. session controla needs_checkpoint, DirectoryBoot, LaunchStorage, acquire, prepare, signal e check. endpoint reúne o proprietário Vold e suas transações, incluindo matches_storage_request. O piloto extrai os métodos reais de transição e aquisição, não o processo Binder. Cinco tentativas deram dois callbacks e uma concessão válida, nenhuma após o segundo reset. A separação não suprime os checks antes nem depois do callback.
* No Refactor eliminei cfg duplicados dos blocos auxiliares e explicitei os imports do codec e dos testes de Zygote. A comparação desde o marcador cfg(test) de mod tests até o final, inclusive a segunda suíte de Zygote, devolveu igualdade literal nas três origens. Prefixos SHA-256 e contagens são e22a2f751b449e (7 Intent), 2f72f26f957266 (9 vold) e 718d900745b4fe (9 Zygote). Esta comparação textual não substitui o catálogo integrado. O legado não foi executado.

## Montagens da campanha

Os sete arquivos existentes mudaram somente os caminhos, a composição dos módulos e os qualificadores de visibilidade necessários às extrações. As asserções foram preservadas. Os 31 controles retornaram código zero com um caso por recibo. A conferência dos logs por Context Mode não encontrou fatalidade. Consulta de índice pela ponte stdio, conferência de revisão e arquivos via daily e leitura direta das âncoras para edição. O índice em 08662da8 indicava 4834 de 4834 antes do corte. Essa contagem não representa economia de leitura. A sincronização e validação integrada ficam com a coordenação.

| CASO | Recibo |
|---|---|
|android_inputs.AndroidInputs.test_intent|052218.NwgDUJWE|
|android_inputs.AndroidInputs.test_probe|052220.D0QMmRw9|
|android_inputs.AndroidInputs.test_exchange|052220.H5GXLAl8|
|volume_calls.VolumeCalls.test_vold|052221.VxA1vI5D|
|custo_pacote.Cost.test_channel_revocation_after_an_accepted_check|052221.c1XjlwVn|
|account_choice.AccountChoice.test_retry|052222.0QS1FH91|
|account_choice.AccountChoice.test_add_snapshot|052223.KgguH47z|
|account_choice.AccountChoice.test_snapshot_diagnostic|052223.9RWB0t10|
|account_choice.AccountChoice.test_offers|052224.r1gUX9W5|
|account_choice.AccountChoice.test_consent_wire|052225.xXxdmemb|
|account_choice.AccountChoice.test_screen_decode|052226.SZpx6Fmz|
|account_choice.AccountChoice.test_missing_snapshot|052226.1Qju6a03|
|authority_services.AuthorityServices.test_schedule|052227.zfGgHxF0|
|authority_services.AuthorityServices.test_publish|052228.sPBwRxVK|
|authority_services.AuthorityServices.test_refusal|052229.KZ4vkvga|
|authority_services.AuthorityServices.test_passive|052229.nE9wexn1|
|authority_services.AuthorityServices.test_restart|052230.FrE4gYl8|
|handoff.HandoffCosts.test_root|052231.PlvaKA1p|
|handoff.HandoffCosts.test_preflight|052231.bDTGArtc|
|handoff.HandoffCosts.test_reuse|052232.6C1fwF36|
|handoff.HandoffCosts.test_return|052233.KOecho3g|
|handoff.HandoffCosts.test_retirement|052234.QugJ8MFN|
|jobs_broadcasts.JobsBroadcasts.test_pending|052234.GDpuVMK2|
|jobs_broadcasts.JobsBroadcasts.test_callback|052235.GH9UuYCE|
|jobs_broadcasts.JobsBroadcasts.test_network|052236.flcwZQ7O|
|jobs_broadcasts.JobsBroadcasts.test_shared|052236.4A2s8s1g|
|jobs_broadcasts.JobsBroadcasts.test_retry|052237.zooxEeYO|
|jobs_broadcasts.JobsBroadcasts.test_backoff|052238.6pjOhkx7|
|jobs_broadcasts.JobsBroadcasts.test_register|052238.1u8UowzM|
|jobs_broadcasts.JobsBroadcasts.test_confirmed|052239.Cp7c4pBb|
|jobs_broadcasts.JobsBroadcasts.test_timeout|052240.8isLfVzY|
