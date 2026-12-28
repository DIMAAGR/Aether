# AET-251 · custo de resolve e reach

[Revisão e matriz de autoridade](revisao_shared_access.md). Entrada sincronizada em `6cf2f2a7`, macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171 2026-11-25), umask 022. Apenas os dois métodos de `src/subsystems/linux/descriptors/volume/shared.rs` mudaram no produto. SHA-256 inicial `c96c21e2fa7b2802e7c198bbc4640475e678697cb241c1d54d579c788a8adcab`, Green `c39e3101a1ef7655331984331ca3da51a870b7df4ecd33ad10d203f15735e3d7`, final `2a364bede181dc6c15f709742a1c0324e93f5f3c1823b8b593b059a114ca43cc`.

## Comandos focais

Cada linha foi executada uma vez por etapa, em série. A saída integral está no diretório de cada execução sob `~/.local/share/aether-context-tools/logs/`, inclusive stderr, stdout e exit.txt.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.shared_access.SharedAccess.test_resolve_allocations'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.shared_access.SharedAccess.test_reach_without_collection'
```

`tests/reconstrucao/shared_access.py` extrai os métodos reais e reutiliza run_harness de volume_roots. Cada unittest compila com `rustc --edition=2024 --test` em diretório temporário e verifica o recibo de um caso exato de libtest. O alocador delega a System e soma alloc, alloc_zeroed e realloc durante a chamada na thread de teste, excluindo preparação da entrada, assertivas e diagnóstico. São contagens de chamadas neste piloto, sem inferência de latência, bytes totais ou desempenho da sessão completa.

| Caso | Red · saída 1 | Green · saída 0 | Refactor · saída 0 |
|---|---|---|---|
| R251-SHARED1 | run-20261228-192238.wGrPoy2R | run-20261228-192314.IFLY30gk | run-20261228-192334.xWXK22cx |
| R251-SHARED2 | run-20261228-192242.NCNcdMgp | run-20261228-192315.ClOryElA | run-20261228-192335.U0kCeGlA |

**R251-SHARED1 · resolve, linha 47.** O caminho privado /data/user/0 exigia uma alocação com resultado ausente. O caminho profundo com barras repetidas, ponto, retorno e byte ff exigia 7 no nome canônico, 6 por /sdcard e 6 por /storage/self/primary. O Red falhou na exigência de zero para o privado. As duas etapas seguintes deram 0 e [1, 1, 1]. O reconhecimento de prefixo usa fatias e verifica a fronteira. O buffer de saída guarda os próprios componentes. A busca reversa só alcança a porção após a raiz do usuário, de modo que subir acima dela falha. A reserva cobre o sufixo inteiro mesmo se houver cancelamentos. Foram conferidos o retorno à raiz, prefixos parecidos, outro usuário, tentativas de fuga e o nome final byte a byte. O argumento original permanece disponível para a regra de barra final de Volume::open.

**R251-SHARED2 · Access::reach, linha 110.** Treze nomes já normalizados com acesso restrito e os mesmos treze com acesso amplo produziram [14, 14] alocações agregadas no Red, [0, 0] no Green e no Refactor. A classificação verifica no máximo três componentes após o usuário. Os controles incluem raiz, Android, media, passagem em data e obb, subárvores próprias, outro pacote, prefixo parcial, diferença de caixa e arquivos gerais. A chamada a everything continua antes da decisão para todos os nomes. Não há cache de permissões entre parent e beyond_passage.

No Refactor, comentários explicitam as razões e os consumidores. O piloto passou a extrair apenas a unidade necessária em cada compilação, eliminando os avisos de imports e código sem uso do Red e Green. As assertivas permaneceram iguais. SHA-256 de `shared_access.py` nas duas primeiras etapas `e4908965ac7860dcaa874cd5a3bc9ad8e4a7844234211427b53d59f00dd573f6` e ao final `bf2285c54768aac7dee27e1761c775620175d73146e42841ea321d02ded5776e`.

O canal tardio ficou ausente na fixture, com erro explícito se accept fosse alcançado. R251-SHARED3 e R251-SHARED4 continuam propostas da revisão. Política, transporte Binder, sandbox, comportamento integrado de arquivos, testes legados e produto completo não foram exercitados neste recorte. Não há mudança de configuração ou superfície de Settings.
