# AET-249 · Entradas Android e reservas da fila Web

Plano aprovado para pilotos, base `f2c73323`. Executar um seletor por vez, em temporário privado, com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.android_inputs.AndroidInputs.test_intent` substituindo o último método. Sem Cargo, emulador ou bateria.

| Caso | Seletor | Prova antes e depois |
| --- | --- | --- |
| R249-AIN1 | test_intent | Ação alheia não deve projetar extras, Bundle truncado continua recusado. Uma categoria sem alocar vetor, ordenação Java estável em colisões. |
| R249-AIN2 | test_xml | Uma consulta para internar chave ausente, sem cópia de ID sem hífen. Conferir bytes e ordem, hífens e recusa de duplicata. |
| R249-AIN3 | test_user | Não alocar segunda lista em audio. Evitar comparar a mesma linha duas vezes em provision e changed_names. Preservar whitelist, nomes mascarados, ordem e mensagens de erro. |
| R249-AIN4 | test_flags | Reduzir alocações temporárias ao formar chaves de core_settings. Comparar lista inteira com e sem overrides e falha de conversão. |
| R249-AIN5 | test_backlog | Rejeitar antes de encode e reservar atomicamente sob concorrência. Devolver exatamente uma vez em sucesso, envio recusado, falha de escrita e descarte de fila. Não criar ciclo de referências nem alocação por reserva além do payload. |
| R249-AIN6 | test_probe | Manter pacote e SDK exatos, posição da instrução nativa, rejeição de autoridade misturada e escrita canônica de sequência e inode. Eliminar cópia do cabeçalho. |
| R249-AIN7 | test_exchange | Mesmo quadro de 32 bytes little endian sem vetor. Truncamento encerra o controle e impede reutilização. |
| R249-AIN8 | test_web_end | Diagnóstico de attach, HELLO, end e saldo após desconexão. Não mudar política de encerramento ou de GONE. |

O proprietário de cada mensagem pendente deve guardar apenas um Arc do contador e os bytes. A reserva é transferida por movimento, inclusive pelo erro de envio que devolve a mensagem. A falha do escritor descarta a mensagem corrente e o receptor com a fila restante. Atomicidade exigida apenas no contador, sem comunicar o conteúdo pelo contador. A inversão de ordem de validações, aumento de capacidade, mudança de identidade ou nova autorização exige reverter o método afetado.
## Medidas e controles

macOS 27.0, Python 3.11.6 e rustc 1.100.1 (20ddd0171) com edição 2024. Logs privados por execução com prefixo `run-20261229-`. Cada Red de AIN1–7 saiu 1 por diferença observada. Os demais registros saíram 0.

| Caso | Red | Green | Refatoração | Observado |
| --- | --- | --- | --- | --- |
| AIN1 | 014752.PE250Aag | 014858.TjVDFOcr | 014937.hE6vMTAs | Uma projeção irrelevante e uma alocação de ordenação para categoria única passaram a zero. SEND válido preservado, envelope truncado recusado, ordem de Aa e BB preservada nos dois sentidos. |
| AIN2 | 014754.2p8h0Vvc | 014900.gxXeocKJ | 014939.0NawFkJr | Inserir A, repetir A e inserir B passou de 5 a 3 operações de mapa. A leitura de um ID compacto passou de 3 a 2 alocações. Mesmos índices, bytes e resultado numérico, recusas de duplicidade e de overflow. |
| AIN3 | 014754.MMJ1UxWt | 014901.uxAJbSNg | 014940.wc9xKFY2 | audio passou de 5 para as 4 alocações do parser. Três linhas comuns passam de 12 para 6 consultas de mapa e a comparação de linhas em provision de 14 para 11. |
| AIN4 | 014755.vUv6Wh5a | 014901.WLykCI3Z | 014940.HO6fMQds | Projeção vazia com 18 saídas, 36 alocações iniciais e 26 ampliações passaram a 20 e 23. Overrides por cada chave, erro para número inválido e ausência de criação de geração. |
| AIN5 | 014755.5IuTq0Zs | 014902.CQBVZjIV | 014941.vQrycnTp e 014949.VynEkOww | Fila cheia rejeitou sem codificação nem alocação no corte final. Oito produtores disputaram 22 bytes, um venceu. A cota chegou a 67.108.864 e voltou a 67.108.842. Descarte e BrokenPipe, antes 44 e 66 bytes após falha, deixaram zero. |
| AIN6 | 014756.O2MLqbVx | 014902.7nYiPOl1 | 014941.VSq3kvLp | Prova com catálogo de uma aplicação sintética. Alocações para a fixture e para solicitação nativa passaram de 16 e 17 a 1 e 2. Rejeições de posição, sinais, zeros, pacote e outros campos preservadas. |
| AIN7 | 014756.wvMnPTpK | 014903.4ctUqyR6 | 014942.PFJnarXp | Uma alocação a zero. Quatro palavras little endian, PID e rejeição de reuso após resposta truncada observados em UnixStream::pair. |
| AIN8 | 014757.THHwFbuC | 014903.XeHhJcL8 | 014942.h7WCygkK | Diagnóstico de bytes debitados após desconexão, 240.042 no original e zero após a mudança em AIN5. HELLO, entrega, attach duplicado, end único e descarte verificados. |

No Green de AIN3 o instrumento contava três get e ainda não incluía os três contains_key. A medição final inclui ambos, com limite total seis. Em AIN5 e AIN8 o Green acusou fetch_update obsoleto no compilador corrente. O laço compare_exchange_weak usa aritmética verificada sem exigir a renomeação recente da API. O seletor final de AIN5 inclui um escritor real, oito quadros de 240.000 bytes de texto antes de desligar o leitor e espera limitada por BrokenPipe, tolerando absorção inicial de todos os bytes pelo kernel. Após descarte do último quadro, o saldo é zero e resta apenas o Arc de Pages. No caso sintético de dois quadros pendentes há três proprietários e uma alocação por envio com canal aquecido, igual à alocação anterior dos bytes. O custo adicional é uma clonagem de Arc, uma devolução e o campo de posse na mensagem. Não se mediu a latência ou a contenção do serviço integrado.

Foram preservados byte a byte os seis sufixos de testes a partir do marcador de módulo de teste, agregados na ordem intent, binary_xml, user_settings, settings/core_settings, web/mod e zygote, SHA-256 `2aa778b6eebf45e885c3f81ec239221854a455d2465e4a31ba1eb15d53603170`. Conferência de espaços em branco nas fontes sem diagnóstico. Sem opção administrativa nova. Sem diferencial de Android executado, sem bateria nem alteração dos perfis admitidos. O [mapa da revisão](revisao_android_inputs.md) distingue o canal próprio de Web da API de Intent e do protocolo de Zygote.
