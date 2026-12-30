# AET-241 · Segunda onda por pasta

Em `372f016a`, as oito filas originais foram repartidas em [40 blocos de leitura](indices/frentes_onda2.tsv). Cada linha referencia um intervalo inclusivo da fila original, com cabeçalho na linha 1. Os blocos cobrem 5.471 posições de 679 arquivos originais. Os nove métodos de container.rs seguem pelo [mapa de migração](indices/migracao.tsv). As contagens representam escopo, sem presumir revisão.

| Frente | Métodos originais | Responsabilidade inicial |
|---|---:|---|
| interfaces | 151 | CLI e entradas do runtime. Acompanhar também interfaces administrativas e Traces fora do denominador congelado. |
| platforms | 722 | Contratos do hospedeiro e afinidade macOS |
| shared | 109 | Algoritmos e codecs independentes do runtime |
| android | 3.006 | Activity, display, pacotes e serviços, em blocos separados por arquivo |
| environment | 20 | Preparação de ambiente |
| linux | 832 | Arquivos e comportamento Linux |
| guest_abi | 5 | ABI do convidado |
| execution | 135 | Execução e fluxo do convidado |
| zephyr | 21 | Orçamentos e pressão de recursos |
| Core | 468 | 454 da fila core e 14 da fila display |
| Coordenação | 2 | Raiz lib.rs |

## Distribuição

Três frentes simultâneas com um responsável por arquivo. A coordenação mantém o Core, as alterações compartilhadas, os índices e a integração. A primeira distribuição abrange interfaces/Traces, Android/installd e Linux/ashmem. Com vaga livre, seguir por environment, guest_abi, execution, zephyr, platforms e shared, voltando aos blocos independentes de Android. Usar no máximo Astra Medium. Reservar análise de contratos e concorrência para Astra Medium e tarefas mecânicas para modelo mais leve quando disponível.

Para cada método registrar chamadores e fluxo, frequência medida ou inferida, trabalho redundante, custo, concorrência, necessidade de reescrita, destino arquitetural e utilidade de log e duração. Controlar sobrecarga com eventos habilitáveis e medir o caminho desabilitado. Não registrar dados de aplicações nem acordar serviços para observá-los. Verificar chamadas indiretas em fonte. Antes de editar, coordenar qualquer destino compartilhado. Preservar os checkpoints individuais das filas de origem.

Registrar por recorte revisão de métodos, otimização, duplicação, reconstrução do Core, QGK, consumidores, observabilidade e validação em separado. A cobertura nova exige correspondência entre posição original, método e evidência. Métodos adicionados depois do inventário entram como suplemento.

## Conferência da partição

Para reproduzir, recuperar cada `wave2/<fila>.queue.tsv` do catálogo local da campanha. Conferir o SHA-256 dos bytes descompactados contra o nome do objeto. Para cada intervalo conferir a quantidade de linhas e a cardinalidade distinta da primeira coluna. Rejeitar intervalos com índices repetidos, arquivos presentes em dois blocos ou frente incompatível com o caminho. Comparar a união dos pares de fila e linha com todas as posições originais. Essa verificação passou para os 40 blocos, sem alterar as filas.
