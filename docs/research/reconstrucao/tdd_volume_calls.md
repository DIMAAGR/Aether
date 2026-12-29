# AET-249 · IVold, inode e allocator

Plano em 6a5059db, antes de editar. [Revisão](revisao_volume_calls.md). Testes independentes `tests.reconstrucao.volume_calls.VolumeCalls`, somente operações inertes. Emissor e leitor extraídos da árvore, dublês para transporte e efeitos. Proibidos arquivos reais de app, alocação gráfica real, convidados, Binder vivo e canais reais.

* R249-VOLX1 test_allocator. Verificar que a rota 2 delega sem preparar outro Writer. Resolver bytes por pixel uma vez. Conferir autoridade, dimensões e tamanho, objetos, cauda, erro de layout, espaço e rotas de consulta.
* R249-VOLX2 test_inode. Medir alocações e crescimento durante codificação em limites de u32, bytes de modo octal e rótulos. Exigir nenhuma cópia de label em registro com sobra. Manter aceitação e rejeição exatas e não preencher identidade ausente.
* R249-VOLX3 test_vold. Resposta com status e carga em uma única escrita de Parcel. Conferir endereçamento, estados, exceções, usuário, interface, ordem de eventos e volume sem listener. Um único buffer novo para consulta simples com retorno.

Manter série de admissão, crédito, verificação de vida, autorização e limites. Reverter por método se houver diferença de efeitos ou bytes. Sem novo suporte de compatibilidade ou controle de Settings.

## Evidência

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1, edição 2024. Seletores individuais executados em série. Substituir NOME por uma linha da tabela. Prefixo dos registros `run-20261229-`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.volume_calls.VolumeCalls.test_NOME
```

ID | NOME | Red (1) | Green (0) | Refactor (0)
---|---|---|---|---
R249-VOLX1 | allocator | 020608.i128c2j2 | 020635.fiO5MfuY | 020657.Nf0Nlqet
R249-VOLX2 | inode | 020601.goa0Pwmc | 020636.5Z44zhr0 | 020659.mc1B1ajh
R249-VOLX3 | vold | 020613.gIg7GYtK | 020637.AvMi56zk | 020700.71el2ZFg

* VOLX1. Primeira montagem 020600.fK4yryKa falhou em compilação por conflito entre Layout da sonda e Layout do allocator. Corrigido com alias local antes do Red válido. De uma alocação fresca e duas consultas de bytes por pixel para zero e uma na rota de sucesso com allocate inerte. O dublê confere os parâmetros e devolve Parcel vazio ou falha. Não mede o custo real do allocator. Refactor mantém a ordem anterior das condições, inclusive dimensões antes de formato.
* VOLX2. Uma alocação nova por registro. Maior número de crescimentos no conjunto caiu de dois para zero. Registro com campo extra passou de uma alocação a zero. Validação de ausência, UTF-8, octal, overflow, label vazio e valores máximos. Refactor nomeou e decompôs o limite do cabeçalho.
* VOLX3. Na primeira observação 020601.8kqNzQ5Z a consulta apresentou três alocações, incluindo inicialização de stderr. O serviço verdadeiro imprime antes de servir. Inserida inicialização de stderr antes do contador do piloto e repetido Red sem alteração de produto. Duas alocações novas na consulta de checkpoint passaram a uma, sem contar realocações. Refactor documentou descarte de resultado parcial e passou a extrair ILLEGAL_STATE diretamente. Conferidos exceção sem cabeçalho de sucesso, consulta vazia, rejeição de PID e interface, listener ausente e notificações de criação e remoção em ordem. Somente dublês de transporte, mídia e estado de lançamento.

Uso de daily para resumo, índice local para pesquisa e Context Mode para processar fontes, diffs e os 11 resultados. wire.rs apareceu defasado durante trabalho paralelo. O piloto usou a fonte atual em disco e o recorte foi conferido diretamente. Diff dos três arquivos sem erro de espaços. Sem inferência de tempo, integração ou economia global. Registro central e sincronização com a coordenação.
