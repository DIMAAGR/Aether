# AET-248 · Supervisão da sessão e recursos da autoridade

Plano anterior ao Red na revisão 45693345. [Revisão nominal](revisao_activity_root.md). Alvo exclusivo `session` em src/core/app/activity.rs. Pilotos sobre trechos da função via tests.reconstrucao.activity_root.ActivityRoot e rustc avulso.

* AR1 test_manifest_collection. Criar arquivo real ou provocar erro do sistema de arquivos com diretório no destino em área privada. Observar gravação, wait, cada join e marca de coleta com dublês. Preservar o momento de publicação do plano, coletar mesmo após falha de escrita e devolver a causa original inclusive diante de falha de wait, monitor ou marca. Exigir todos os joins após wait com status. Em erro de wait manter o retorno sem marca ou alegação de coleta. Sem Full ou sem activation.jsonl não criar essa marca.
* AR2 test_hosted_decisions. Extrair admissão, preparação da autoridade e projeção de Hosted. Sem spawn, com sockets locais e dublês de plataforma. Medir construções e descartes de Decisions por fase e por retenção. Exigir compartilhamento da mesma identidade Arc pelo avaliador e pela projeção. Preservar setup só para Prepare hospedado, vínculo de pacotes em Prepare e Preview hospedados e autorização de titular. Não alocar decisões no caminho sem lease nem na recusa prévia por titular incompatível.

Não mover a gravação para antes da autorização. Não substituir o protocolo privado de drenagem por um sinal ao PID. Não alterar timeouts, regras de admissão, controles do legado ou rotas QuickCore. Reverter o recorte se alterar a precedência das falhas, a titularidade ou as decisões vistas pelos consumidores.

## Execução focal

macOS 27 arm64, Python 3.11.6, rustc 1.100.1, uma invocação por caso em cada fase. Diretório privado transitório criado pelo helper de selecao.py.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.activity_root.ActivityRoot.test_manifest_collection'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.activity_root.ActivityRoot.test_hosted_decisions'
```

| Etapa | AR1 | AR2 | Observado |
| --- | --- | --- | --- |
| Red | run-20261228-232612.rkK7XR9b | run-20261228-232613.f5ZA4mpy | Ambos 1. Apenas write na falha de gravação. Uma autoridade criada em diagnóstico sem lease, esperado zero. |
| Green | run-20261228-232629.x3oFSIj8 | run-20261228-232632.RtnWoaCR | Ambos 0. Resultado de publicação retido, wait e joins antes da devolução. Construção das decisões condicionada ao lease. |
| Refactor | run-20261228-232643.luaUMWMU | run-20261228-232645.vCLHCSF7 | Ambos 0. Precedência expressa por published.and(terminal), comentários de vida útil e identidade. |

Cada Green e Refactor executou um unittest por invocação. AR1 confirmou o erro bruto da gravação preservado diante de erro de espera ou de marca, três joins após status inclusive com monitor recusado e outro em erro de join, nenhuma marca sem status e recusa de marca mantendo o próprio erro quando a gravação foi bem-sucedida. AR2 confirmou uma construção e um descarte por composição hospedada válida, nenhum para diagnóstico ou titular rejeitado antes da composição. A identidade do token compartilhado foi comparada com Arc::ptr_eq. O piloto usa um token sintético para representar o contrato dos clones, não executa a autoridade real. O trecho cfg(test) de activity.rs permaneceu idêntico a 45693345. Sem Cargo, execução de legado, processo Android real ou comprovação de prazo de encerramento.
