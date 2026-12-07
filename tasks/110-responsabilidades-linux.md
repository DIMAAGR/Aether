# AET-110 — Organizar handlers e recursos Linux

**Estado** — Concluída.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 7

Após 1, separar por commits `dispatch/file_syscalls/clock`, `descriptors/exports` e `runtime/identity`. `threads/futex` separa fila, wake e requeue, `threads/clone` mantém entrada/saída da thread e destinos C. Coordenar a pinagem com 6a.

## Critérios de conclusão e validação

A–E conforme handler. Comparar flags, fd fechado/reutilizado, estado/cursor ProcFS, TID, clear/wake, filas, códigos de relógio e ordem dos locks. Para chamada SVC, D mede transição além da rotina chamada. Reverter o grupo afetado em seu commit. O padrão de trace continua o anterior.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter por grupo de handlers, catálogo, identidade, futex ou clone.

## Resultado

A execução partiu da AET-109 em `67371ff`. O ponto público `linux::syscall` reexporta a função concreta de despacho. O mesmo match escolhe os mesmos handlers. Leituras e consultas de metadados conservam a ordem de aquisição de SPACE e FILES e a posição dos descritores. O catálogo fica na tabela sob o mesmo mutex. A identidade retém cwd e nomes nas mesmas células. A saída da thread conserva a restauração da pilha, a retirada do pin, o store Release para clear_child_tid e o wake. Cada grupo passou pelos dois Clippy e inventários, pelos cinco frames release, pelos 20 símbolos e pela M00. O rustdoc comparou 491 declarações em 62 páginas públicas por perfil. [Execuções por subpasso](evidencias/110-validacoes.tsv)

| Commit | Responsabilidade |
| --- | --- |
| `39e42bd` | separa despacho estático, relógios e syscalls de arquivo |
| `c22503f` | separa a publicação de recursos da tabela de descritores |
| `93cc515` | agrupa a identidade Linux do processo e da thread |
| `9785e4a` | isola as filas e operações de futex |
| `9f5859f` | reúne clone e frames de saída das threads Bionic |
| `c91f24e` | nomeia erros compartilhados na fronteira da ABI Linux |

**Constantes da ABI.** `linux/errno.rs` é privado e define os valores positivos de EFAULT, EACCES e EBADF. Os handlers aplicam o sinal na fronteira Linux. O frame de encerramento consulta a mesma constante MUNMAP do dispatcher. Os demais números continuam junto ao contrato que os interpreta. As fixtures diferenciais continuam com valores independentes.

**Transição de syscall.** Um ensaio release exclusivo de medição chama a ponte ARM64 real de GETPID, verifica a soma dos PIDs e lê o relógio fora do laço. O caminho inclui salvamento e restauração do frame e o dispatcher. A contagem começa na chamada ao símbolo da ponte. A emissão do stub no sítio e o preparo de imagens têm provas separadas. Doze pares alternaram os dois executáveis. Cada processo mediu oito lotes de 500.000 chamadas depois de um aquecimento. O traço ficou desligado. [Rotina](evidencias/110-ponte-getpid.rs) · [Durações, checksum e logs individuais](evidencias/110-ponte-getpid.tsv)

| Driver | Mínimo, p50, p95 e máximo (ns/chamada) |
| --- | --- |
| AET-109 | 12,908, 13,055, 14,923, 19,204 |
| AET-110 | 12,930, 13,140, 14,815, 19,194 |

**Compatibilidade e memória.** A referência Android API 35/16 KiB preservou as 72 classificações e os 11 controles de segurança em cada perfil. O bootstrap Bionic retornou 40. As duas fixtures ProcFS cobriram leitura e materialização, cursor, TID, TLS e sincronização. APEX 0004 preservou os oito status e o inventário de artefatos. O ensaio ART reuniu 90 amostras e a comparação macOS alternou os dois drivers para referências, barreiras e memória. [Amostras agregadas, GC, CPU, RSS e dispersão](evidencias/110-desempenho.tsv)

**Estabilidade.** Os logs registram 200 rodadas e 0 interrupções, com paralelismo padrão de libtest. A série de conclusão exige 100 sucessos consecutivos em cada perfil.
