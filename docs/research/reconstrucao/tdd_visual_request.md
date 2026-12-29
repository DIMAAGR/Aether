# AET-247 · Vida útil dos descritores de split

Plano anterior ao Red, 40648878. [Análise dos consumidores](revisao_visual_request.md). Apenas verified_code, verified_splits e InstalledCode::acquire em src/core/app/activity/visual_request.rs. Sem mudanças nas funções de hash, enumeração, admissão, supervisão, limites ou provas legadas.

O chamador que pede a base para leitura descarta o vetor de splits após validar todos. A proposta é entregar cada par verificado a um callback local. A consulta transitória deixa o par cair imediatamente. A aquisição para lançamento retém cada par em ordem até o descarte do código. Um erro de abertura, identidade ou digest interrompe o percurso antes da base. Manter a enumeração independente da base no fim, observável se surgir outra instalação durante a validação. Nenhuma autorização nova decorre da validação transitória.

Cada seletor usa a mesma extração dos métodos, arquivos temporários de teste, descritores reais e contadores de abertura, verificação, metadados e destruição. A etiqueta de arquivo é simulada e o comparador de conteúdo determinístico consome os bytes em vez de medir SHA. A prova não exercita os xattrs do macOS, o custo criptográfico ou um APK real. A enumeração e a ordem de validação são de produção. Um diretório duplicado injetado no último comparador deve ser detectado quando a base é buscada.

* VR1 · tests.reconstrucao.visual_request.VisualRequest.test_transient_splits. Sem splits, uma enumeração e uma base. Com três, dois percursos, três pares em sequência, depois base. Duas consultas de metadados do arquivo por verificação bem-sucedida. Pico de um descritor de split vivo, zero ao retornar. Uma duplicata posterior invalida a seleção antes da base.
* VR2 · tests.reconstrucao.visual_request.VisualRequest.test_retained_splits. InstalledCode retém os três descritores nas posições e versões corretas. Um erro no terceiro evita a base nos dois consumidores e libera todos os anteriores. Na via de aquisição os três podem coexistir, na transitória apenas um. Recusar modo e etiqueta incorretos antes de consumir bytes.

Comandos independentes e em série somente na janela autorizada. Reverter apenas a entrega dos pares se houver mudança de ordem, perda de controle ou retenção insuficiente. Redução prevista de recursos simultâneos na verificação transitória, sem alegar redução de bytes lidos.

## Execução de 28/12/2026

macOS 27 arm64, rustc 1.100.1, Python 3.11.6. Um teste por processo em série, pelo auxiliar selecao.pilot. Comando de VR1, trocando o último nome para VR2.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.visual_request.VisualRequest.test_transient_splits'
```

Evidência local com prefixo `run-20261228-`. Códigos 1, 0 e 0 para cada sequência.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| VR1 test_transient_splits | 230422.bFg9ZSNx | 230436.pHlFOUY2 | 230448.ePLVNiIL |
| VR2 test_retained_splits | 230425.5svSLkuJ | 230438.eEsw38ce | 230450.cu0zTZfR |

Os dois Red mostraram pico de três descritores de split, esperado um na via transitória, tanto no sucesso quanto na recusa do terceiro. No Green, verified_code:172 usa drop e InstalledCode::acquire:318 acumula os pares entregues por verified_splits:181. No Refactor a fatia é obtida uma vez, com o motivo da diferença de posse nos dois consumidores. Ambos passaram com o mesmo piloto. O lançamento manteve três descritores, o transitório teve pico de um e a falha não deixou nenhum. No sucesso com três splits, foram observadas duas enumerações e oito consultas de metadados de arquivos. Na recusa de conteúdo do terceiro, uma enumeração e cinco consultas. O injetor de duplicata impede a abertura da base depois da troca de topologia.

Resumo Git via RTK, consultas por fonte e processamento dos logs originais com Context Mode. A comparação com o original confirmou igualdade de verify_apk e de todo o bloco de testes existente. Sem Cargo, regressão, laboratório Android ou medição de latência.
