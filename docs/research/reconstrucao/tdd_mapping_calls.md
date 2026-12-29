# AET-241 · operações lógicas do espaço convidado

Plano antes da edição, f2c73323, [revisão](revisao_mapping_calls.md). Um piloto Rust isolado por seletor de `tests.reconstrucao.mapping_calls.MappingCalls`. Extrair métodos reais, substituir somente dados, escopo e sincronização por tipos locais. Sem VM, arquivo, proteção, convidado ou chamada de host. Não mudar ABI, proprietário ou decisões de acesso.

* MC1 test_fragments. Remover janelas sobre intervalos com buracos, oráculo linear por fragmento para início, fim, deslocamento e crédito. Medir alocações e crescimentos sem contar montagem. Sem temporários quando a capacidade basta.
* MC2 test_names. Oráculo por posição de entrada, cisão, corte, ausência, bytes vazios e liberação final. Nenhuma cópia de bytes em corte simples, uma adicional na cisão não vazia. Nomes sem ordenação, intervalos disjuntos.
* MC3 test_queries. Comparar consultas de imutáveis e prefixo contínuo ao percurso integral, contar comparações em janela final com 4096 mapas.
* MC4 test_sync. Preservar retorno, ordem e tamanho do pedido, distinguir flag zero, sync e async. Controlar imagens, buraco, offset, limite, formato, pin, rejeição e erro do dublê. Medir buscas até o último dono.

Reverter por método em caso de divergência. Regressões integradas ficam para o lote. Sem nova configuração ou comportamento Android a expor.

## Resultado focal

macOS 27.0 arm64, rustc 1.100.1 edição 2024, Python 3.11.6. Na raiz, repetir uma vez por nome abaixo substituindo NOME. Logs locais com prefixo `run-20261229-`. Cada Red saiu 1 por divergência na contagem após os controles funcionais. Cada Green e Refactor saiu 0, um piloto por processo. Não houve Cargo, host mapeado, operação síncrona real nem regressão integrada.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.mapping_calls.MappingCalls.test_NOME
```

ID | NOME | Red | Green | Refactor
---|---|---|---|---
R241-MC1 | fragments | 015413.WMCbcddu | 015443.eEU5aMiX | 015504.CqkgFAtp
R241-MC2 | names | 015415.tDoqkF4x | 015446.xIwDvcak | 015506.WQvo5aDx
R241-MC3 | queries | 015416.YGlvcI4w | 015447.Rb2Df7xB | 015506.RLjEE7mo
R241-MC4 | sync | 015417.dJNoWZDN | 015448.O9av0nyO | 015507.PqUGmVNm

* MC1 mapping.rs remove:149. Em 253 janelas com capacidade disponível, pior par lexicográfico (alocações novas, crescimentos) passou de (2, 0) para (0, 0). As duas bordas são recortadas in situ. Só a cisão no mesmo mapa replica as referências, com posição, offset e contagem de proprietários conferidos. Sem folga, a inserção ainda pode crescer o vetor.
* MC2 clear_names:186. Nas 1012 combinações de 0–3 nomes e janelas, pior par (distância à quantidade necessária de cópias não vazias, crescimentos) de (2, 0) para (0, 0), capacidade máxima após remoção integral de 3 para 0. Ordem e bytes conferidos contra modelo independente. Não mede a duração de retenção de capacidade com nomes remanescentes.
* MC3 mapped_prefix:235 e overlaps_immutable_file:131. Concordância com modelo por byte em 496 janelas. Consulta final sobre 4096 mapas contíguos, 4096 visitas para cada operação antes, 14 comparações e visitas somadas por operação depois. A partição pode custar mais para um acerto imediato no início.
* MC4 syscalls/advice.rs msync_probe:245. Sobre 4096 mapas e uma página de imagem, duas páginas consultadas com flags zero passaram de 8192 visitas de mapas para 26 comparações. Consulta síncrona no índice final passou de 8192 para 13. Não inclui busca na imagem nem trabalho do host. O limite do índice usa tamanho exato contido na soma arredondada verificada. Recusas não geram chamadas adicionais no registro do dublê.

Refactor explicitou invariantes, evitou drain vazio e interrompeu o percurso assim que o prefixo atinge o limite. O piloto imprime as contagens de consultas. Diff verificado sem erro de espaços. Context Mode para consultas, trechos, eventos dos 12 logs e diff, RTK daily para revisão e resumo, releituras locais para exatidão da edição. Sincronização e inventário sob coordenação central. Nenhuma inferência de velocidade de execução ou de economia global a partir destas contagens.
