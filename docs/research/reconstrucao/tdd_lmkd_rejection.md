# AET-245 · Recusa sem reprodução de dados pelo LMKD

[Triagem](triagem_logs_ea1c.md). Em `clients.rs::Service::command`, entre a leitura de até MAX_REQUEST (52 bytes) e o despacho, `Request::parse` pode não reconhecer nenhum comando. Hoje a mensagem Debug desse ramo enumera a fatia bruta e atribui o PID. A saída deve conter exclusivamente `level=WARN event=lmkd.ignored bytes=N` com o tamanho observado, inclusive quando há palavra incompleta. Escrever de modo tolerante a falha, sem extensão de vida da carga ou nova dependência. Nenhum ajuste de autorização, protocolo, resposta, inscrição, boot, registro ou política. Não há nova opção de Settings.

Pilotos seletivos em `tests.reconstrucao.lmkd_rejection.LmkdRejection` com `Service::command` e parser reais. Recepção sintética, efeitos inesperados falham. R245-LRJ1 `test_invalid_packet` compara linhas inteiras incluindo tamanho mínimo parcial, máximo e evento inválido, segue com inscrição legítima com cauda incompleta, WouldBlock e EOF. R245-LRJ2 `test_closed_stderr` repete a sequência com pipe sem leitor no filho, deve completar sem abortar ou fechar prematuramente o cliente. Nenhum dado real.

macOS 27.0 e rustc 1.100.1, edição 2024, em diretório privado transitório. Uma seleção por vez no dia 29/12/2026. Comando reproduzível substituindo MÉTODO pelo nome indicado.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.lmkd_rejection.LmkdRejection.MÉTODO
```

A primeira montagem omitiu MIN_ADJ e MAX_ADJ no recorte do protocolo, E0425 em `064804.PcSm6pGM` e `064807.Pw50FjVr`. Incluídas as duas constantes reais de registry sem mudar expectativas. Red em `ea1c5ca1` com saída 1 dos dois seletores. LRJ1 `064823.6Y20EXdj` reproduziu bytes decimais e PID sintético em vez das três linhas permitidas. LRJ2 `064825.h0OWIeGB` observou saída 101 do filho com o pipe sem leitor. Não se verificaram transporte físico de LMKD, controle de pressão ou concessões de outros processos.

Green após a publicação de `4dcc1f15`. LRJ1 `064926.wUeV0mjr` e LRJ2 `064929.moMK2CHP`, saída 0. Único ramo alterado em `src/subsystems/android/lmkd/clients.rs:91–97`, `Service::command` ignora erro de escrita de stderr após parse sem comando. Não se percorrem mais os bytes para formatá-los e o campo numérico deriva de count, não de um tamanho declarado pelo cliente. Não se mediu latência. Refactor explicitou a invariável na origem e retirou dependência de comentário de registry na montagem. LRJ1 `064935.AjGlI54l`, LRJ2 `064938.tu8dvyR0`, saída 0 em ambos. As únicas linhas observadas no primeiro piloto contêm comprimentos 3, 52 e 8. A inscrição de evento continuou com máscara 2 depois de quatro retornos sem efeito e o fechamento aconteceu no EOF.

A semântica Android de ignorar o pacote permanece a do parser local. A mudança atinge exclusivamente o diagnóstico no host. Não requer nova expectativa diferencial de Binder ou de socket. Reversão isolada do ramo restaura o defeito de exposição e interrupção, sem mudança de dados persistidos. Integração e regressão do lote ficam pendentes.
