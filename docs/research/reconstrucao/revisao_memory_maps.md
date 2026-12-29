# AET-241 · reservas, mapas anônimos e arquivos no Darwin

Revisão em 93520ed5. Linhas anteriores à mudança. [Plano, controles e registros](tdd_memory_maps.md). As decisões abaixo referem-se aos caminhos de produção. Não se altera o regime de publicação de código, o tamanho da página convidada, o acesso a arquivos ou a configuração do runtime.

## [reservation.rs](../../../src/platforms/macos/memory/reservation.rs)

| Método | Decisão e custo |
|---|---|
| new 35, with_hint 39, base 71, len 75 | Manter reserva privada inicialmente inacessível, dica sem MAP_FIXED, alinhamento, comprimento, indicação de posse e vetor vazio sem alocação. base e len são consultas locais. |
| load 85 | MAP1. Remover o segundo mprotect apenas quando a proteção RW aplicada com sucesso antes da cópia já é a final. A página ainda não aparece em loaded e a reserva é de uso exclusivo. Preservar verificações de extensão, alinhamento, dados, sobreposição, transição para None/R/RX e invalidação de instruções. |
| write 153 | Manter soma verificada e contenção em um único intervalo RW. A busca linear pode custar por relocação. Não ordenar loaded sem evidência de escala e preservação das divisões. |
| make_read_only 176, make_executable 203 | Manter verificação de intervalo RW, troca de proteção antes da alteração de metadados e até três fragmentos. A segunda operação invalida instruções. Em subsystems/execution/loader/binding.rs 70,119,126 são etapas posteriores às relocações, distintas da carga. |
| protect 231, regions 248 | Manter mprotect e errno, consulta de regiões efetivas ao host sem cache de estado. |
| release 257, unmap 271, Drop 289, invalid 300 | Manter verificação explícita após liberação, flag somente depois do sucesso e tentativa terminal de limpeza quando necessário. O erro fatal no Drop impede prosseguir com posse indefinida. Manter classe e texto dos erros. |

Em src/subsystems/execution/loader/segments.rs 27–48 e 79–112 a reserva local é preenchida antes de retornar o objeto. A via com segmentos chama load por segmento, e protection_for 116 associa escrita a RW após validação do ELF. A via de compatibilidade carrega primeiro RW e depois escreve. Em execution/process/initial_stack.rs 21,73,85 calcular o SP não publica a reserva durante a cópia. Em execution/process/diagnostic_vdso.rs 23–24 e platforms/macos/thread_pointer/library.rs 353–371, imagens RX passam por tratamento próprio. jit.rs 37–64 publica e invalida instruções independentemente de MAP1.

O segundo pedido RW não compara estado anterior, não detecta remapeamento e não estabelece protocolo de publicação. A mudança pressupõe o contrato de acesso exclusivo já exigido para copiar. A primeira proteção pode falhar e continua sendo obrigatória. Com R ou RX, falha após a cópia ainda exige descarte da reserva pelo consumidor. Reutilizar uma faixa após esse erro pode encontrar dados anteriores, pois a cópia precede a redução de acesso e o registro em loaded. Não se declara rollback de conteúdo.

## [anonymous.rs](../../../src/platforms/macos/memory/anonymous.rs)

| Método | Decisão e custo |
|---|---|
| native 11 | Manter proibição de RX no caminho de dados. |
| check 21, map_with_placement 53 | MAP2. Devolver internamente a granularidade obtida de protection.rs 108–112, que chama sysconf, e usá-la também para o endereço devolvido. Não substituir tamanho do host pelo do convidado nem criar cache global. |
| map 38, hint 48 | Manter distinção entre substituição de intervalo de posse comprovada e preferência ignorável. Em linux/memory/syscalls/map.rs 326–342 a chamada depende da origem do mapeamento. |
| grow 88 | Manter validação das duas extensões, tentativa sem substituição no endereço adjacente, fallback apenas por falta de espaço e remoção do destino provisório em falha. Chamador em syscalls/map.rs 681. Outras consultas a page_size entre operações não foram objetivo do teste. |
| protect 144, unmap 157, move_pages 172 | Manter validação individual dos intervalos, recusa de sobreposição, checagem de PROT_EXEC e ordem de remoção após remapeamento. Consumidores em syscalls/protection.rs 105,122 e syscalls/map.rs 542,625. |
| install_rx 203, remap 239 | Manter validação da região única efetiva, cópia para JIT, conferência da proteção retornada, destino exato e consulta complementar JIT. Não confundir a visão lógica RX com flags Mach de JIT por thread. |
| is_free 274, Advice::darwin 319, advise 330 | Manter consulta real no intervalo antes da admissão em linux/memory/mod.rs 112 e tradução de conselhos em syscalls/advice.rs 43 sem alterar proteção. |

Todos os demais usos de check descartam o retorno após propagar erro. Nenhuma verificação foi suprimida. Resposta incoerente de endereço pelo host continua gerando erro. Não se introduziu munmap em endereço inesperado sem prova de propriedade.

## [file.rs](../../../src/platforms/macos/memory/file.rs)

| Método | Decisão e custo |
|---|---|
| lock_exclusive 12, lock_shared 16, try_lock 22, unlock 90 | Manter flock não bloqueante e erro imediato. Unlock sobre descrição viva permite revogação mesmo com duplicata. |
| WriterLease::acquire 44, inode 52, lock_byte 59, Drop 76 | Manter clone para pin do volume, descrição independente de SQLite para lock por byte e liberação explícita. Em linux/descriptors/volume/recovery.rs 210,459,571 as concessões podem sobreviver ao descritor original. |
| sync_shared 99, map 110 | Manter msync síncrono em syscalls/advice.rs 273,318, tamanho e offset alinhados, base fixa sem overflow, proibição de RX e escolha de compartilhamento por chamada. |
| ReadOnlyMap::deref 173, Drop 181, metadata 191, new 198 | Manter tamanho lógico distinto do arredondado e descritor vivo. Preservar revalidação após a leitura. private_files.rs 92–94, core/app/doctor.rs 43–60, core/app/activity/system_profile.rs 651–659 e android/package/inspection/file.rs 67–89 lidam com fontes diferentes. Conferir só comprimento não demonstra estabilidade de versão nem impede truncamento concorrente. O contrato exige origem imutável. |
| shared_memory 229, readonly_shm 275, writable_shm 279, check_shm 283 | Manter nome efêmero exclusivo, abertura O_RDONLY independente de O_RDWR, unlink antes de dimensionar, verificação do comprimento vazio e depois do tamanho final, tipo, links e flags. F_GETFL não está nos metadados de tamanho. Uma nova descrição recebida precisa validação própria. Consumidores em linux/ashmem.rs 140, android/graphics_allocator.rs 147 e android/settings/generation.rs 78. |
| temporary_directory 306, resolve_temporary_directory 315 | Manter caminho canônico de confstr compartilhado antes do confinamento. OnceLock conserva sucessos e permite repetir falhas. |
| anonymous 333, empty_backing 340 | Manter dimensão posterior, entropia, um vetor de caminho com capacidade prévia reaproveitado na colisão, criação restrita e desvinculação imediata. |
| Pixels::new 547, source 571, canvas 576, read 581, pixels 594, Drop 603 | Manter validação independente de leitura ou escrita, cópia delimitada, acesso mutável só no canvas e desmontagem pelo dono. Em iosurface_hub.rs 262,471 e android/display/surface_flinger/app_layers.rs 81–83,265,344,674,952 as imagens e suas concessões podem mudar. Reutilizar por número de fd introduziria risco de identidade. |

A montagem do nome de shared_memory pode alocar, mas a troca por formatação manual não foi justificada perante as verificações de autoridade e o custo de abertura. Nesta unidade file.rs ficou integralmente preservado. Não se inferiu segurança do mapeamento diante de agentes externos que violem o contrato de posse.

Context Mode recuperou fontes e consumidores e processou inventários, assinaturas, resultados e comparação dos blocos de teste. A leitura numerada confirmou os trechos críticos. daily forneceu revisão e resumo das alterações. Sincronização da árvore compartilhada pela coordenação.
