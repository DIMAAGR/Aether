# AET-241 · consultas Mach por página, cópias e residência

Base 82643d44, continuação da [revisão de mapeamentos](revisao_memory_maps.md). Escopo de leitura do estado corrente do próprio processo. Autoridade e sincronização pertencem ao chamador. A consulta não concede acesso, não revoga proteção e não autoriza confiar em resultado antigo.

## [protection.rs](../../../src/platforms/macos/memory/protection.rs) e [regions.rs](../../../src/platforms/macos/memory/regions.rs)

| Método e linha | Decisão |
|---|---|
| Protection::to_native 14 | Manter enumeração de quatro estados sem concessão RWX. |
| ObservedProtection::violates_wx 35 e fmt 41 | Manter consulta booleana para a observação escolhida pelo consumidor e escrita no formatador sem materializar String auxiliar. |
| Region::effective_protection 75 e fmt 91 | Manter visão de execução sem escrita para marca JIT e exibição dessa visão. O estado efetivo não substitui o cru para análise de W^X e a marca não comprova isolamento perante código nativo hostil. |
| protections 103, page_size 108 | Manter lista de intervalos relativos e consulta de granularidade do host. Não substituir pela página Android. Em MAP2 já se eliminou uma repetição local na validação do retorno de mmap. |
| protection_at 118 | MAP3. Consulta uma página do host alinhada para baixo mas materializa toda a resposta em Vec para inspecionar apenas o primeiro elemento. Exigir região inicial cobrindo o deslocamento zero e retornar visão efetiva. |
| regions::query 7 | MAP3 e MAP4. Compartilhar travessia entre resposta pontual e lista. Manter intervalo relativo, chamadas Mach, lacunas, fim sem regiões, propagação de erros e observação por chamada. Tratar estouro de limite e falha de avanço antes de publicar resposta. |
| published_jit 76 e 107 | Manter consulta adicional somente para proteção crua RWX com feature, conferência do endereço e tag. Sem feature, não inventar janela de escrita. A segunda chamada obtém outra informação e não constitui redundância. |

Em src/subsystems/linux/memory/mod.rs 214–255 accessible verifica soma, arredondamento e posse de cada página protegida por SPACE. A configuração coalesced-guest-memory-diagnostics possui via alternativa para intervalos, com cobertura integral e fallback. Na via usual, para N páginas admissíveis há N consultas pontuais e até N alocações de listas não vazias. Não suprimir owns_page nem compartilhar permissões entre páginas ou momentos. Em syscalls/protection.rs 134,265 também há verificações após alterações e antes de reutilizar código. Já Reservation::regions, release, jit::publish e anonymous::install_rx precisam da faixa ou de sua cobertura integral. A checagem de liberação não pode desaparecer.

Em regions.rs a ABI pede contagem em palavras, estruturas com empacotamento de quatro bytes e tamanho conferido em compilação. Na fonte pública [XNU, vm_map_region](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/vm/vm_map.c#L14782-L14887), os ramos básico de 64 bits e estendido preenchem object_name com IP_NULL. A presença de argumento de saída não demonstra vazamento de porta. A fonte é referência de implementação e não identificação da revisão do kernel da máquina. Não trocar formato, tamanho ou função de consulta neste recorte. O caminho básico já encerra KERN_INVALID_ADDRESS e recusa outros erros. A origem da região retornada pode anteceder a origem da consulta.

## [copy.rs](../../../src/platforms/macos/memory/copy.rs) e [diagnostics.rs](../../../src/platforms/macos/memory/diagnostics.rs)

| Método e linha | Decisão |
|---|---|
| read 8 | Manter mach_vm_read_overwrite e exigir status e comprimento exato. Exemplo de cadeia em linux/fd_events.rs 157–180 e linux/binder.rs 153. A autorização prévia da faixa não garante sucesso da cópia. |
| write 27 | Manter validação de largura u32 antes da observação e da chamada. Propriedade e ausência de aliases são pré-condições do chamador, inclusive linux/memory/access.rs 53. Não substituir por ponteiro direto. |
| enter 16 e Scope::drop 21 | Guardar valor TLS anterior e restaurar ao sair. Em linux/diagnostics.rs 28–45 o escopo permanece na mesma thread da invocação. O tipo não impede por si só transferência para outra thread. Não mover essa guarda para trabalho assíncrono. |
| Counters::new 43, observe 68, Observation::drop 60 | Manter inicialização estática, 512 serviços e 3 operações. Com feature, contar chamadas, bytes solicitados e faixas de tamanho de leitura e escrita. Medir o primeiro e um a cada 64 por serviço e operação. O denominador é chamada solicitada, inclusive erro posterior, e não bytes comprovadamente copiados. Sem feature não há observação na fronteira. |
| report 85 | Manter varredura de 1536 posições no encerramento e emissão dos totais não nulos. Leituras Relaxed não entregam instantâneo coerente de todos os trabalhadores. Não exportar endereços ou conteúdo. |

## [residency.rs](../../../src/platforms/macos/memory/residency.rs)

ResidentPages::count 15–63 recebe um intervalo de posse vigente, verifica alinhamento e buffer não vazio, consulta lotes e exige a contagem integral antes de acumular. Separar páginas externas de internas, excluir fictícias e especulativas e computar sujas só internas. Em linux/memory/observation.rs 40–66 os intervalos são ordenados, as imagens contíguas agrupadas e o mesmo buffer de 4096 palavras é reutilizado. Erro parcial aborta a amostra local antes de atualizar o pico. A consulta de page_size se repete por intervalo. Uma prova futura pode passar a granularidade do host junto da amostra inteira, mas não confundir a unidade retornada com PAGE_SIZE do convidado. Não fundir intervalos cuja posse ou continuidade não esteja provada.

## Plano focal anterior à edição

- R241-MAP3 `tests.reconstrucao.memory_details.MemoryDetails.test_point_without_vector`. Extrair travessia real e tipos, dublê estritamente local de Mach com respostas ordenadas e contagem de chamadas. Uma página mapeada deve dispensar alocação transitória. Manter lista completa onde solicitada e não retornar a resposta pontual antes de verificar os erros da faixa. Provar início no meio da região, lacuna inicial, corte no fim, erros básicos e estendidos, fim sem região, marca exata, marca divergente e diferença entre proteção crua e efetiva.
- R241-MAP4 `tests.reconstrucao.memory_details.MemoryDetails.test_progress_and_bounds`. Exigir soma de limite representável antes da primeira chamada, recusa de retorno cujo fim estoura e recusa de resposta sem avanço. Dublê limitado a uma sequência finita para não travar a prova em Red. Manter consulta vazia sem FFI, endereço seguinte fora da faixa e último intervalo representável. Não modificar regra de autoridade sob SPACE ou atenuar resposta de erro.

Reversão independente da remoção da lista e das guardas de intervalo. Nenhum cache, atalho por sessão ou mudança de exposição em Settings. Não executar VM de convidado, alterar páginas reais ou medir tempo nesta unidade.

## Evidências de implementação de 29/12/2026

Base conferida contra 7beafa17 sem diferença nos dois módulos de produção antes do corte. macOS 27.0 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6. SELETOR recebe um nome completo do plano por invocação.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R241-MAP3 | run-20261229-001319.lFFnjYQ0 | run-20261229-001358.3Sn3Qyv1 | run-20261229-001427.E1XA6jlm |
| R241-MAP4 | run-20261229-001321.Wr0VDPNx | run-20261229-001359.IZurtIe0 | run-20261229-001428.Gh40kOOS |

Ensaios preliminares run-20261229-001310.VAVmBurS e run-20261229-001310.asStBVkx, saída 1, inconclusivos. Faltava a constante PROT_NONE no dublê. A correção ocorreu antes do Red de produção.

MAP3. Uma consulta pontual bem sucedida antes alocava uma vez e agora aloca zero no trecho contado. visit executa a travessia em ambos os casos. query recebe cada região na lista, protection_at guarda apenas a primeira e continua até o fim, descartando o resultado em erro. Os controles simulam os dois layouts de resposta Mach no ramo de identificação JIT. Proteção crua RWX sem tag válida continua observada como tal. Conferência da faixa integral, lacuna inicial, erro após região válida e falha da consulta adicional não foram suprimidos.

MAP4. Três respostas sintéticas sem tamanho ou sem avanço consumiram a sentinela e retornaram sucesso em Red. Em Green e Refactor as três retornaram InvalidData antes de outra consulta. O estouro do limite pedido retorna InvalidInput sem FFI. O de uma resposta retorna InvalidData. Faixa vazia, último intervalo representável, retorno posterior ao fim e o ramo sem JIT continuaram operantes. Refactor esclareceu o contrato de descartar respostas parciais e a diferença entre o início anterior ao endereço e o fim que precisa avançar.

Sem chamadas reais a Mach, concessão de escrita ou execução de código publicado. Os testes só instrumentam uma cópia sob diretório privado. Revisão de fontes e comparação local com Context Mode e resumos via daily. Integração, efeitos temporais e dados do kernel real continuam separados.
