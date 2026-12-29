# Áudio e netd · Controles isolados

Plano sobre 1ad2897c. [Decisões por método](revisao_audio_netd.md). Restringir pilotos à serialização, decisão local e interpretação de bytes com canais em memória. Sem HAL, acesso à rede, consulta de certificados reais ou execução de legado.

| ID | Seletor | Hipótese e oráculo |
|---|---|---|
| AN1 | test_groups | Uma passagem dos atributos por grupo. Conferir bytes inteiros, incluindo nome, offsets de tamanho, contagem, tag e ordem, com prefixo previamente escrito |
| AN2 | test_identity | Não procurar cliente em Allocate. Uma busca por Acquire/Release autorizado, sem compartilhamento de UID ou PID, sem acesso em recusa e sem mutar contador em erro |
| AN3 | test_query | Zero alocações próprias para pergunta e resposta de erro. Leituras de até 256 bytes, fragmentação, NUL, EOF, limite de 1024, falhas e resposta sintética |
| AN4 | test_keys | Uma busca por chave existente. Reiniciar no primeiro elemento quando ausente. Cobrir extremos u32/u64, vazio, remoções e fim sem alterar cursor |

AN5 dispensado. HostService::run só entrega a próxima morte após consultar active. A primeira falha de forget em Reporter::died já interrompe o transporte.

## Resultado de 29/12/2026

macOS 27.0 Apple Silicon, Python 3.11.6 e rustc 1.100.1, edição 2024. Cada execução usou diretório privado e um seletor em série. Reproduzir com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.audio_netd.AudioNetd.test_groups'`, trocando o sufixo conforme a tabela. IDs locais em `~/.local/share/aether-context-tools/logs/run-20261229-`. Cada Red saiu 1 por custo. Green e Refactor saíram 0 com um caso por execução.

| ID | Red | Green | Refactor | Verificação |
|---|---|---|---|---|
| AN1 | 013426.kd8JSzcw | 013449.dL89lbO5 | 013505.z9JyvmWp | 630 → 315 visitas, bytes integrais iguais |
| AN2 | 013428.UO2PUaa2 | 013449.lUfXVqzv | 013505.g7pJvrCM | 2 → 0 buscas em duas alocações, 5 preservadas nas operações de referência |
| AN3 | 013429.rqpCIsK0 | 013450.3zAfq9rN | 013506.7NCouVh4 | Máximo 2 → 0 novas alocações na resposta de erro simulada |
| AN4 | 013429.kzdkmgDZ | 013450.hqGpdr4E | 013506.5cFsLUpz | 34 comparações ordenadas → orçamento de uma busca com uma comparação adicional permitida |

Green preencheu a contagem após a escrita, limitou a consulta de cliente a referências, substituiu o vetor de pergunta por 1280 bytes locais e usou uma busca inclusiva de cursor. Refactor nomeou a resposta negativa e explicitou as invariantes de posse, limite e enumeração. AN3 usa Read/Write em memória, escrita parcial, Interrupted, BrokenPipe e resolvedor simulado. Nenhuma resolução real ou transformação de endereço foi testada. AN4 compara chamadas de Ord num mapa de 4000 chaves, sem inferir duração por chamada. Context Mode para pesquisa e processamento, RTK para estado e recursos, diff sem falha de espaços e sufixos de legado conferidos. Sem Cargo.
