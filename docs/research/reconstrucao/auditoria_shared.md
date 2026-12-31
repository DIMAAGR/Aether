# AET-241 · Revisão independente das fronteiras de Shared

Base de produção `9543d343`, conferência de registros até `be65d091`. GitNexus em `fefb1b58`. O grafo anterior à consolidação de Binder ainda contém seu conversor local. A revisão cruzou relações CALLS com as fontes e os diffs exatos das migrações. A conexão local stdio do Context Mode recuperou as filas, os recortes e os recibos. O primeiro pedido de retomada usou uma sequência de outra sessão e o novo diário estava vazio. A continuidade veio dos registros versionados.

As referências a testes distinguem recibos anteriores, leitura de controles e casos pendentes. Esta revisão não executou baterias e não libera a etapa de desempenho.

## Consolidações de Subsystems

### Manifesto e identidade

**Correção documental confirmada.** Em `48a2c7d1` o antigo `environment/manifest.rs#71:4#hex` recebia comprimento variável, exigia o tamanho exato em bytes e aceitava apenas dígitos ASCII ou a–f minúsculos. O destino que preserva a assinatura é [identity.rs 14](../../../src/core/foundation/identity.rs#L14), `hex_text`. A linha 22 fornece o adaptador `hex` que fixa 64. O registro de Subsystems passou a apontar para a linha 14 após a revisão.

[admission/digest.rs 49](../../../src/subsystems/android/admission/digest.rs#L49) reexporta ambos. O [manifesto](../../../src/subsystems/environment/manifest.rs) importa pela admissão na linha 7, usa 64 caracteres para o resumo, os signatários, a linhagem e as divisões nas linhas 166, 349, 370 e 427, e 32 na linha 332. As referências como callback não aparecem entre os consumidores diretos de `hex` no grafo consultado. A validação textual de identidade pertence a Core. O emissor de dígitos em Shared produz saída e não admite identidades.

**Limite da prova.** [manifest_cost.py](../../../tests/reconstrucao/manifest_cost.py) linhas 11, 32 e 76 usa os validadores reais e entradas de 32 e 64 caracteres. R247-MAN1 e R247-MAN2 são controles positivos pertinentes. A primeira leitura da linha de migração tinha o campo de testes vazio. Solicitei ao dono a referência de prova. Sem recibo específico, não considero demonstradas as recusas de comprimento incorreto, texto maiúsculo ou caracteres externos ao alfabeto.

### Zephyr

**Acordo com os dois registros de origem.** Em `fb786bdd` as operações ANGLE e Software convergiram para [runtime.rs 82](../../../src/subsystems/zephyr/runtime.rs#L82). O grafo e as linhas 123 e 189 confirmam a construção da sessão e a atualização após pressão de memória. Manter no domínio gráfico. O limite do buffer usa o menor entre orçamento da sessão e teto do backend. O código antigo aplicava somente o teto padrão. Essa correção de limite deve permanecer visível no histórico, pois não é mera renomeação. O cache de shaders é zero em Software e segue o orçamento em ANGLE.

No [teste de capacidade](../../../src/subsystems/zephyr/runtime.rs#L202), quatro limites, dois backends e três níveis de pressão formam 24 combinações. O teste confere os valores esperados separadamente da comparação com a função de projeção. Os recibos de [Zephyr](rodada_zephyr.md) confirmam E0425 em `Vxfu8zXk`, dez testes aprovados no piloto isolado `JEBrM5GA` e sete testes Python em `k6UxXPsi`. R250-ZEP1 identifica o controle nativo. O nome do módulo no piloto histórico difere da seleção atual. O piloto não constitui uma execução posterior do seletor nativo.

### Binder e emissão hexadecimal

**Acordo com a consolidação em Shared.** Em `9543d343` [reference_capture.rs](../../../src/subsystems/android/binder/reference_capture.rs) passou a importar `digest_hex` na linha 10 e a chamá-lo nas linhas 106 e 119. O antigo laço convertia cada byte em dois dígitos minúsculos, preservando zeros. [digest.rs 36–49](../../../src/shared/algorithms/digest.rs#L36) conserva a ordem e a representação para entradas arbitrárias. O nome antigo permanece disponível para o teste, sem segunda implementação produtiva. A captura continua responsável pela escolha de bytes, limites e formato do registro. Nenhuma regra de captura passou a Shared.

O [piloto Binder](../../../tests/reconstrucao/binder_capture.py) usa os dois auxiliares reais e confere todos os valores de byte e a entrada vazia. Os outros dois pilotos continuam verificando o orçamento e a saída. Nos [recibos do dono](subsystems_arquitetura.md), `8S9LbKlM` registra E0425 e `NrMK9QLE` confirma nove casos aprovados nas famílias R249-CAP, R245-BCC e R245-RCLG. Isso sustenta a equivalência dos bytes. Não há medição nova do tempo da captura.

### Leitura de palavras Linux

**Consolidação adicional após os quatro casos iniciais.** Na árvore de trabalho sobre `be65d091`, [sockets/mod.rs 8](../../../src/subsystems/linux/sockets/mod.rs#L8) importa o leitor [u64_at](../../../src/shared/codecs/binary/little_endian.rs#L12) sob o nome local. [binder/mod.rs 68](../../../src/subsystems/linux/binder/mod.rs#L68) mantém o adaptador que converte índice de campo em deslocamento de bytes. A leitura little-endian é genérica. A posição e o contrato de tamanho continuam no protocolo.

O grafo anterior aponta sete consumidores e a fonte os confirma. Os dois métodos `message` estão em sockets/mod.rs e sockets/packets.rs. Junto de `message_of` em inet/messages.rs usam cabeçalhos de 56 bytes. `set_option` em inet/options.rs usa 16 bytes nos dois campos. `decode` em rights.rs restringe a entrada com `get(..HEADER)` antes da leitura. Em Binder, `write_read` usa cabeçalho de 48 bytes e `submit_parcel` prepara uma transação de 64 bytes.

O [controle R241-LW1](../../../tests/reconstrucao/linux_words.py) confere os campos 0, 1 e 7, a posição desalinhada 9 e os últimos oito bytes. O recibo `BtVZoDIF` registra a primeira execução. Em `vFcvs053` a montagem INET não incluía o módulo Core e quatro casos falharam com E0433. Após a correção da montagem, `3dVBjUkV` registrou dez casos aprovados em 6,115 s. Concordo com a separação das responsabilidades. Não há conclusão de desempenho.

## Dois impedimentos de Linux

**Conservar pendências distintas.** [ashmem.rs](../../../src/subsystems/linux/ashmem.rs) chama diretamente `core::foundation::identity::uuid_text` em 45 e 71. A [política](../../../tools/architecture/policy.tsv) permite a Linux os contratos de Core e não contém essa aresta para foundation. O reconhecimento canônico da forma 8–4–4–4–12 pertence à identidade. Levar a regra para Shared exclusivamente para contornar a política não resolve a propriedade do contrato.

* `device_path` 41 recebe o identificador de inicialização e retira um único LF terminal antes de validar e concatenar o prefixo do dispositivo. GitNexus aponta `grant_shared_memory`. Não exigir a versão de UUID usada em Settings neste caminho.
* `settings_array` 69 exige o tamanho específico e confere versão quatro e variante após a validação dos 36 bytes. GitNexus identifica `view`, `settings_reader` e `received_settings`. Preservar a ordem das verificações antes do acesso às posições 14 e 19.

Uma decisão de dependência precisa do coordenador e dos donos de Core e Linux. Requer controles de comprimento, maiúsculas, LF extra, versão, variante e tamanho de Settings. A marca gráfica de ashmem alterada depois do grafo é independente dessas duas chamadas.

## Interfaces

**Amostra de seis decisões e uma fronteira em aberto.** O dono de Interfaces confirmou as distinções abaixo. Não extrapolar esta amostra para a totalidade da fila.

| Operação | Conferência independente |
|---|---|
| [bench.rs 564](../../../src/interfaces/cli/bench.rs#L564) | `summary` ordena o vetor próprio de i64, rejeita entrada vazia, escala, calcula média e mediana e usa o índice de p95 por teto. GitNexus aponta print, repeat e stats. Admin filtra f64 finitos e calcula desvio absoluto mediano. A fórmula do percentil por si só não justifica unificação. |
| [launch.rs 345](../../../src/interfaces/cli/launch.rs#L345) | `default_launch_regime` adapta o padrão da distribuição. O binário empacotado escolhe QuickCore e o restante usa Regime::default. Não há decisão de disponibilidade ou de admissão do convidado. O recibo `XtEF7OBQ` confirma um teste em 3,303 s. [R241-DIST1](../../../tests/reconstrucao/cli_distribution.py) cobre duas compilações e os argumentos explícitos. |
| [apps.rs 96](../../../src/interfaces/cli/apps.rs#L96) | `supersede` usa busca binária no resultado de container_states. [inventory.rs 94–95](../../../src/core/app/activity/visual/container/inventory.rs#L94) ordena por pacote, prioriza o diretório canônico e deduplica. A abertura preserva o nome antes da publicação em 172. A pré-condição da busca está atendida. |
| [apps.rs 104](../../../src/interfaces/cli/apps.rs#L104) | `run` reúne três listas temporárias. A filtragem e o preenchimento de ausências afetam a apresentação. A fonte não altera o registro no disco nem a autoridade do pacote. R241-CW1 é a referência do catálogo. |
| [validation.rs 10](../../../src/interfaces/cli/natural/validation.rs#L10) | `check_hold_seconds` converte para u16 e valida 1–300 segundos. As três rotas naturais e os parsers explícitos usam a mesma faixa. Manter os diagnósticos de sintaxe na CLI. Referência R241-CL4. |
| [suggestions.rs 7](../../../src/interfaces/cli/natural/suggestions.rs#L7) | `edit_distance` admite transposição adjacente para closest. A inspeção de Shared não encontrou outra operação com o mesmo contrato. Referência R241-CLI1. |

**Pendente fora das seis decisões.** A faixa `PACKAGE_SOURCES` de 0 a 5 aparece em validation.rs 8 e 52, launch.rs 389 e manifest.rs 461. A validação do domínio não é equivalente à produção de mensagens da CLI, nem à recusa de opção repetida. Interfaces confirmou o impedimento de propriedade e de política antes de introduzir API. Verificar 0, 5, −1, 6 e repetição nas duas sintaxes. Não confundir com limites numéricos iguais de outros domínios.

## Platforms e uso por Shared

Sete operações conferidas na fonte e no registro de Platforms. O dono confirmou a distinção de métricas de consumidores. As 66 linhas com `process::sealed(` em 33 arquivos são referências textuais. O levantamento de Platforms separou 59 pares de arquivo e nome e 56 nomes distintos, incluindo testes. A consulta CALLS em `fefb1b58` não retornou um chamador para `sealed` e a fonte confirma o uso direto em [testing.rs 40](../../../src/shared/testing.rs#L40).

* [process/mod.rs](../../../src/platforms/macos/process/mod.rs) 392 e 407. `ready_to_fork` prepara libnotify antes do fork. `sealed` reserva o buffer no pai, enumera descritores no filho e exige o fechamento em exec dos descritores acima dos três convencionais. A preparação do comando e os erros de enumeração pertencem à plataforma. A consulta nominal de testes não altera o contrato do host.
* Linhas 491 e 500. `inherit_adapter_endpoint` comunica o número no argumento e `inherit_private_fd` mantém o objeto vivo para o callback do processo filho. A concessão explícita depende da ordem de preparação do comando. A seleção do endpoint continua a cargo do adaptador.
* [session_usage.rs](../../../src/platforms/macos/process/session_usage.rs) 150 e 195. `snapshot` não repete um PID já encontrado na árvore. `shared_bytes` limita a leitura a dois segundos e reconfere a identidade do processo. É estimativa por objetos de memória. A escolha do instante de repouso e a composição dos picos pertencem ao [observador de Core](../../../src/core/app/activity/startup/memory.rs) nas linhas 69, 70 e 143.
* [app_launcher/icon.rs 10](../../../src/platforms/macos/app_launcher/icon.rs#L10). `write` prepara o recurso ic10 específico do bundle e usa criação exclusiva. A conversão de imagem é parte da construção do launcher. Nenhum consumidor genérico em Shared foi demonstrado.

Conferi separadamente os dois arquivos protegidos de isolamento. `src/shared/testing.rs` e `tests/common/mod.rs` conservam os hashes de [base.tsv](base.tsv). O teste de integração recebe nome completo e usa Command::new. O unitário deriva o nome do módulo e delega ao comando selado. A diferença de ambiente de lançamento impede substituir o unitário pelo análogo de integração sem nova prova. A [decisão 157–158](shared_continuo.md#isolamento) mantém os auxiliares unitários no proprietário atual.

## Amostra de Core

A revisão independente dos 16 registros iniciais de Core ocorreu após a entrega `084b6875`. A [fila 196–201, 214–216, 218–219 e 235–239](core_onda2.md) e as fontes conferem quanto a proprietário e posição. Os pontos abaixo explicitam chamadas que exigiram complementar o grafo.

| Recorte | Evidência |
|---|---|
| startup/memory.rs, seis métodos | dispatch.rs 103 e window.rs 238 chamam idle. startup/mod.rs 137 e 208 consomem finish e launch. memory.rs 143 chama add por iteração. observe só troca a amostra para um pico estritamente superior. O envio termina antes do join nas linhas 153–155. |
| startup/receipt.rs, um método | startup/mod.rs 101 chama parse importado localmente. O teste de apresentação confere identidade e retirada. |
| system_fonts.rs, dois métodos | direct.rs 341 chama map. share valida o arquivo aberto e compartilha os bytes confirmados, sem segunda leitura. A primitiva do host não escolhe o digest esperado. |
| trace_match.rs, dois métodos | readiness.rs 72 prepara Marker sob demanda. O scanner reaproveita os deslocamentos para busca em bytes opacos. |
| visual/binding_check.rs, cinco métodos | A verificação de launcher inclui identidade do componente e UID. A imagem de instalação é descartada na linha 103 antes do segundo registro. A comparação verifica permissões sem concedê-las e o diagnóstico agrega erros independentes. |

Os recibos anteriores confirmam sete testes aprovados em `vAsphF0z`, 15 em `XJOrRgnI`, 16 aprovados e oito ignorados em `S8vHFv5x` e cinco aprovados em `XBM9WqCI`, dois deles de binding_check. Na primeira leitura, a seção de 235–239 não citava o último recibo. O coordenador incluiu a referência, conferida na revisão seguinte. As provas exercitam contratos por grupo e não demonstram isoladamente cada ramo de idle ou launch.

## Ampliação para os 44 registros seguintes de Core

O cruzamento sobre a árvore de `be65d091` verificou o arquivo, a posição e a função em cada linha. As responsabilidades declaradas correspondem à composição observada. A exceção documental é distinguir o chamador imediato de um consumidor indireto. A coordenação recebeu os casos abaixo.

* **Startup, 12 funções.** O relógio de entrada de main.rs 28 chega à medição de bench.rs 36 e 74. O registro emprestado de [Window::record](../../../src/core/app/activity/startup/mod.rs#L20) só existe em Measure. O campo de consumidores inicialmente citava Phase::Preview. Também há chamadas em binder_domain/direct/presenter nos métodos command, present e show, em quickcore/mod.rs 101, 105 e 127 e em quickcore/binding.rs 286. A coleta de recibos aparece em quickcore/mod.rs 128 e session/collection.rs 105. A supervisão confere o par de arquivos após a retirada, antes de usar seus marcos. Os caminhos interativo e em segundo plano não recebem tempo de medição por inferência.
* **Administração, 15 funções.** A [consulta](../../../src/core/app/activity/visual/administration.rs) distingue ausência de erros de permissão e mantém a ordem das aplicações. A medição de uso percorre descritores e consulta a estrutura anterior apenas quando os dados atuais estão ausentes. A limpeza conserva exclusividade e volumes. O recibo `y6ejNAn3` cobre três testes de reset, incluindo espera por todos os empréstimos e recuperação após interrupção. As demais decisões estão sustentadas aqui pela leitura de código.
* **Aprovação, seis funções.** [Received::read](../../../src/core/app/activity/visual/container/approval.rs#L5) liga os arquivos verificados à proposta. Além da prévia e da atualização silenciosa, install_with_options chama a função em container/mod.rs 175. install_received confere o resumo esperado em 188 e a completude em 195. As informações da prévia servem para apresentação. A atualização silenciosa exige registro e origem compatíveis, autorização de atualização pelos signatários e controle de versão.
* **Inventário, 11 funções.** Em [inventory.rs](../../../src/core/app/activity/visual/container/inventory.rs), verify_admitted e check_stored mantêm ordens diferentes de leitura de partes e base. A primeira verifica partes na abertura. A segunda libera a base antes das partes na instalação. Os chamadores imediatos de check_stored são publish_silent, update_in_place, write_update e publish_with_options em [publication.rs](../../../src/core/app/activity/visual/container/publication.rs) 179, 199, 275, 311 e 344. A atribuição inicial a install_received era indireta. list_containers tem três reexportações públicas. A busca textual em src, interfaces e tests não encontrou chamada interna. Isso não autoriza retirar essa API.

O recibo `nK9RA6b8` confirma 12 pilotos das famílias approval_cost, container_owners, apk_set, preview_identity e native_admission. Esses pilotos apoiam a revisão de conjunto. Nenhum recibo de grupo equivale a cobertura por ramo.

## Revisão da publicação a3ed6689

A publicação inclui a leitura de palavras Linux descrita acima e a consolidação do limite de nomes de container. A fonte de [environment/manifest.rs 75](../../../src/subsystems/environment/manifest.rs#L75) já reunia tamanho de até 230 bytes e gramática Android. A fachada de environment exportava o predicado e o limite. Não há regra correspondente em Shared. A direção de dependência Core/app para environment já constava da política.

No diff, nove verificações compostas passaram a chamar `container_package`. A verificação isolada do teto em install_rules conserva o erro específico por meio de `PACKAGE_LIMIT`. A publicação continua conferindo a identidade do APK após o predicado. O contrato do inventário que apenas filtra nomes de candidatos não foi ampliado por analogia. O [piloto R247-IDT3](../../../tests/reconstrucao/identity_text.py) cobre a fronteira. Os recibos `19u3yNTX` e `QjK1OMcy` confirmam, respectivamente, 43 testes Python e 53 testes nativos aprovados. Estes números pertencem aos grupos de validação.

## Novas fronteiras em Linux e na janela

* **Publicação de diretório.** [opening.rs 226](../../../src/subsystems/linux/descriptors/volume/opening.rs#L226) exige dois níveis sob o prefixo de instalação, com campos de 24 bytes terminados em dois sinais de igualdade. [publication.rs 106 e 110](../../../src/subsystems/linux/descriptors/volume/publication.rs#L106) aplica o reconhecedor ao diretório ou ao pai do arquivo publicado. Em [neighbors/code.rs 137](../../../src/core/app/activity/visual/neighbors/code.rs#L137), a consulta requer o arquivo base.apk, valida a parte de pacote e não exige aqueles dois comprimentos. A coincidência do prefixo não permite substituir uma política pela outra. Recomendei ao dono controles de comprimento 23, 24 e 25 e presença ou ausência do arquivo final.
* **Máquina de janela.** [State::step e code](../../../src/platforms/macos/window/state/mod.rs#L273) preservam transições e estrutura da palavra de controle no apresentador. O shell executa as ações devolvidas por step. O helper de teste eventually não tem o mesmo contrato temporal. O grafo e as linhas 315, 366, 384 e 439 confirmam quatro consumidores de code. A primeira leitura do registro de Platforms citava somente close e request_size. Encaminhei step e withdraw ao dono.

## Recibo 19a7253d e consumidores recentes

O recibo `241-migration.IH2ZUnMu/requirements-19a7253d/calls-core.stdout` foi lido por `review.inventory`. Na fotografia consultada, todos os alvos de 89 registros Core, 124 Shared, 467 Platforms e 164 Interfaces apareciam no relatório. Entre 1.072 registros de Subsystems, faltava o destino de `subsystems/linux/verity/store.rs#44:4#hex`. Os números medem presença de posições, incluindo destinos compartilhados. Não são contagens de métodos distintos ou de critérios aprovados.

**Verity.** A conferência de `0ff4ee7a` mostra que [store.rs](../../../src/subsystems/linux/verity/store.rs) transferiu o uso produtivo de `object_name` para `append_hex` na linha 53. A linha 46 apontada inicialmente pelo registro é uma fixture sob `cfg(test)` que delega a `digest_hex` e devolve bytes. O leitor de produção a exclui. Encaminhei o commit e a localização ao dono para representar a consolidação produtiva sem remover a referência de teste.

**Grafo.** De `fefb1b58` a `a3ed6689` as relações CALLS com destino em Shared passaram de 519 para 521. A comparação por arquivo, função e chamador não mostrou perdas. O grafo novo liga `u64_field` e `sockets/mod.rs::message` ao leitor comum. Os quatro usos de submódulos por alias e os dois usos de digest_hex na formatação de captura Binder foram verificados diretamente na fonte. Uma contagem restrita às arestas subestimaria esses usos.

**Configuração do kernel.** [procfs.rs 223](../../../src/subsystems/linux/procfs.rs#L223) preserva o enquadramento gzip de um bloco, o comprimento u16, seu complemento e o comprimento final. A implementação antiga de CRC refletido tinha o mesmo valor inicial, polinômio e complemento final de [checksum.rs](../../../src/shared/algorithms/checksum.rs). A nova chamada serializa o resultado little-endian sem novo complemento. O contrato é local e continua presente, embora o cálculo use Shared.

O [piloto R241-GZ1](../../../tests/reconstrucao/procfs_gzip.py) compara a saída com um quadro independente usando zlib e verifica a descompressão para configuração real, vazio, vetor de referência, todos os bytes e 65.535 bytes. Com 65.536 bytes, um filho separado deve terminar com 101 e o diagnóstico de comprimento. O controle é negativo. O recibo vermelho foi `VovltBlu`, seguido de um caso aprovado em `Rjab6GTj`. Não se mediu tempo do caminho produtivo.

**Janela e palavras de tamanho fixo.** Em [packet.rs](../../../src/platforms/macos/window/packet.rs) 132–170, `Body::fill` compartilha o prazo restante entre leituras. `words` e `long` preenchem arrays de largura conhecida e usam from_le_bytes. A leitura de uma fatia por posição em Shared não substitui a operação de I/O com prazo nem acrescenta validação a um array de tamanho exato. O mesmo raciocínio impede misturar o hash de endereços do perfil de alocação, o resumo const de versões Android e a referência em bytes dos testes da janela. Eles diferem no elemento consumido, no tratamento da sentinela ou na necessidade de uma referência independente.

## Outras 29 decisões de Core

As 11 decisões de publicação, seis de remoção e 12 de transação foram comparadas com os corpos, as relações e o grupo nativo `QjK1OMcy`. Os donos permanecem coerentes. O conjunto de 53 testes inclui outros módulos. A evidência específica de transações inclui troca de origem, reserva estranha, perda de reserva e retirada.

* [publication.rs](../../../src/core/app/activity/visual/container/publication.rs) verifica identidade da base e compara quantidade e sequência de splits. O chamador imediato de publish_silent é install_received em container/mod.rs 250. O caminho silencioso passa antes por approval.rs 152. Além de are, location.rs 474 chama matches_set em validate_admitted.
* [removal.rs](../../../src/core/app/activity/visual/container/removal.rs) distingue abertura para medição e criação de armazenamento. A retirada pressupõe o nome admitido e o volume em posse de quem o remove. Não se transfere essa coordenação ao mecanismo de arquivos.
* [transaction.rs](../../../src/core/app/activity/visual/container/transaction.rs) liga a reserva à identidade da origem. A movimentação confere posse e descritor antes da operação exclusiva. A limpeza após falha e a recuperação só atuam em reservas reconhecidas. Reservation::for_directory também chama denied. A renomeação bem-sucedida continua sendo o ponto de publicação.

## Fronteiras propostas depois de 19a7253d

**Prefixo de dados privados.** A árvore contém cinco literais completos de `Library/Application Support/Aether` em Core. O prefixo lexical é compartilhável em constants. A resolução de HOME e a abertura por descritor têm regras próprias. [display.rs 136](../../../src/core/app/display.rs#L136) resolve o diretório de preferências para quatro chamadas identificadas no grafo, incluindo window_shape e zoom. [location.rs 35–61](../../../src/core/app/activity/visual/container/location.rs#L35) exige caminho absoluto e abre os componentes separadamente. [environment.rs](../../../src/core/app/activity/visual/environment.rs) distingue criação da raiz e leitura de declaração ausente. Preservar criações condicionais, UID e tratamento de NotFound. Android confirmou dois usos produtivos do literal em contas e microG. O cache de assinatura usa componentes em produção e o caminho inteiro nas fixtures. Nenhuma operação de resolução de HOME deve migrar para Shared.

**Leitores little-endian.** Na amostra de 1.072 decisões de Subsystems, o filtro por fatias convertidas com try_into seguido de unwrap ou expect encontrou 22 expressões em dez métodos. Foram excluídos o próprio destino compartilhado e os retornos opcionais. A contagem mede expressões, não ocorrências em execução nem migrações aprovadas.

| Operações | Expressões | Conferir antes de delegar |
|---|---:|---|
| sigaction e sigaltstack | 6 | Arrays do protocolo de sinais, máscara e offsets, inclusive configuração de compilação. |
| network_config::control e binder::ioctl | 9 | Atributos e objetos de tamanhos distintos. Revalidar a origem de cada intervalo. |
| guest_abi::entries e fd_events::poll | 3 | Largura por linha fornecida por chunks_exact e deslocamentos fixos. |
| ashmem::drawing e capabilities::get | 2 | Sufixo de 88 bytes obtido por checked_sub e get, cabeçalho da chamada de capacidades. |
| bind_uevent e inet::message_of | 2 | Endereço de 12 bytes e cabeçalho de mensagem. |

Os responsáveis concordaram com o uso de `u16_at`, `u32_at` ou `u64_at` quando o chamador já prova a largura e preserva o contrato de falha. Subsystems vai conferir os pilotos de extração antes de propor edições. O retorno opcional de logger::format e a marca em iosurface_hub::parse_tag requerem exame próprio. Não se classificou uma divergência de formato como índice válido.

## Ambiente e revisão da publicação 649fecb6

Os 15 registros de [environment.rs](../../../src/core/app/activity/visual/environment.rs) entre 278 e 292 correspondem às posições e responsabilidades declaradas. A constante relativa em [paths.rs](../../../src/core/constants/paths.rs) preserva a distinção entre o diretório de preferências e a raiz de aplicação por descritor. A escolha de ambiente permanece no Core.

* implied propaga erro de consulta. O modo de automação tem precedência sobre o tipo de ambiente. Os usos confirmados incluem launch.rs 26 e 234 e control.rs 26. O predicado de nome aceita até 64 bytes e exige início alfanumérico minúsculo ou numérico. Hífen e sublinhado podem aparecer depois do primeiro byte.
* root usa os descritores obtidos com a política de criação do chamador. declaration fornece o padrão só para ausência. child conserva o UID do pai e in_use distingue contenção dos demais erros recebidos.
* Area::open adquire a trava compartilhada e confere a identidade do diretório reaberto. control.rs 66 pede abertura sem criação e launch.rs 269 com criação. O método check em launch.rs 276 exige o resumo pelo intervalo de comprimento exato e confere a versão do arquivo depois da leitura.
* hold_app retém os prefixos das três hierarquias de volume durante a operação. A enumeração ordenada recusa nomes inválidos. A outra função open apenas abre para leitura. reset_environment mantém as travas durante a retirada. O caminho de recuperação em launch.rs 98 e 106 só seleciona sobras próprias antigas, trata contenção e desaparecimento e reporta os demais erros sem decidir a abertura.

O recibo `YB3RtLoS` confirma 27 testes aprovados, sem ignorados. A conferência de ambiente verificou a composição pela leitura de fonte e não atribuiu os 27 testes ao mesmo método.

## Revisão da captura de alocações no host

O grafo aponta `intern_stack` como consumidor de `hash_frames` e `stack` e `metadata` como consumidores de `push_hex`. O código de [registros](../../../src/platforms/macos/alloc_profile/records.rs) mistura endereços inteiros e reserva zero como sentinela. O [formatador](../../../src/platforms/macos/alloc_profile/report.rs) usa buffer fixo e representação com prefixo 0x sem zeros à esquerda. Trocar pelo emissor de dois dígitos por byte de Shared alteraria a saída e o armazenamento usado durante a captura. A trava e o reconhecimento de reentrada continuam locais ao alocador. Além de atexit_finish, main.rs 44 chama finish explicitamente. As linhas 151 e 220 de records.rs complementam os usos de uptime_ns que o grafo associou apenas a init e finish.

## Reavaliação da identidade Verity

Na conferência posterior, o registro de `verity/store.rs#44:4#hex` passou a indicar o destino produtivo `shared/algorithms/digest.rs#44:15#append_hex` com o commit `0ff4ee7a`. Essa correção resolve a divergência de localização encontrada no recibo anterior. A fixture permanece fora do inventário produtivo.

O diário local do Context Mode informou bloqueio temporário do banco ao registrar uma chamada. A consulta de histórico foi recuperada pela conexão stdio sem mudança de configuração. O grafo permaneceu disponível. A divergência de localização acima foi observada antes do bloqueio e reconferida depois.

## Despacho de sockets e fronteira de descritores

**Consolidação histórica.** Antes de `f6258dee` o método `endpoint` obtinha o stream Unix sob uma guarda própria de FILES. [route](../../../src/subsystems/linux/sockets/mod.rs#L74) classifica Inet, Packets e Stream e obtém o modo de espera usando a tabela já emprestada. O grafo liga a função a get_option, set_option, get_own_name e look_up. O último atende get_peer_name e as operações de envio, mensagem e recepção. O contrato permanece em Linux. A consulta da tabela e a projeção de erros não são mecanismos genéricos de Shared.

**Delimitação dos testes.** [R251-LKU3 e R251-LKU4](../../../tests/reconstrucao/syscall_lookups.py) exercitam o despacho de RECV, SEND e RECVMSG. Não bastam para afirmar cobertura dos quatro consumidores de nome e opções. [R251-SHD1 e R251-SHD2](../../../tests/reconstrucao/socket_holds.py#L137) incluem os quatro nomes na tabela de funções. R241-LCX4 exercita get_option e R243-S1 confere organização. Encaminhei essa distinção a Subsystems. Identificar a fixture não comprova sua execução após a consolidação.

**Primitiva de disponibilidade.** Na versão anterior à proposta, pipe_has_data em fd_events.rs e available em inet.rs usavam FIONREAD e um inteiro nativo. O primeiro projetava a contagem em um booleano e testava retorno igual a −1. O segundo usava check com retorno negativo. Ambos preservavam o erro do sistema. Propus deixar a leitura de descritor na plataforma e o teste de positividade no consumidor que precisa dele. A quantidade pronta não deve ganhar semântica de encerramento por conta dessa reorganização.

**Capacidade de buffer.** O proprietário da projeção de SO_SNDBUF e SO_RCVBUF de pacotes Unix é Linux. O formato observado em [packet_stream.rs 103](../../../src/platforms/macos/packet_stream.rs#L103) aplicava limite de 212.992, dobro e pisos distintos de envio e recepção. A [opção INET](../../../src/subsystems/linux/sockets/inet/options.rs#L106) usa o mesmo valor padrão e outra expressão para o valor configurado. Não unificar os pisos. A sincronização da atualização, o mínimo do transporte Darwin e a preservação do valor anterior em falha nativa continuam contratos do canal. Parecer enviado aos dois donos, sem antecipar adoção da proposta.

## Cinco criações históricas do Core

A conferência comparou a declaração no commit citado, o pai do commit, a posição atual e os consumidores. Os cinco registros têm correspondentes na fonte. A primeira versão do inventário usava a segunda revisão de candidates como referência de criação. Informei ao coordenador a diferença entre a origem e a reescrita. As duas revisões representam a mesma identidade.

| Posição atual | Origem e contrato | Controle focal existente |
|---|---|---|
| [inventory.rs 87](../../../src/core/app/activity/visual/container/inventory.rs#L87) | `f31cfcd3` criou candidates com BTreeMap. `ed2f8241` substituiu a estrutura por ordenação de Vec e deduplicação. installed_now e container_states recebem a pasta canônica antes do índice de realocação. | [R247-PW5 e PW7](../../../tests/reconstrucao/package_watch.py) |
| inventory.rs 101 | `f31cfcd3` criou candidate_metadata. Ausência e dados inválidos permitem omitir a entrada. Os demais erros continuam visíveis nos três pontos 122, 142 e 167. | R247-PW6 |
| inventory.rs 108 | `f31cfcd3` criou candidate_directory. A pasta canônica abre pelo descritor do pai e a alternativa passa por locate. O nome do pacote continua sem sufixo na resposta. | R247-PW5 e PW6 |
| [publication.rs 63](../../../src/core/app/activity/visual/container/publication.rs#L63) | `ff9d3868` introduziu record na linha 62. O escritor único é chamado na atualização e na publicação inicial, linhas 265 e 321. | [R247-PUB1](../../../tests/reconstrucao/publication_record.py) |
| [environment.rs 47](../../../src/core/app/activity/visual/environment.rs#L47) | `722fc880` introduziu valid_name na linha 46. A função valid transforma a recusa em erro de entrada. A enumeração filtra pelo mesmo predicado sem fabricar diagnósticos. | [R247-ENV2](../../../tests/reconstrucao/environment_root.py) |

O recibo nativo de grupo `YB3RtLoS` não substitui os controles focais da tabela. A revisão confirmou a presença das seleções em cases.tsv e a extração das funções pelos pilotos, sem nova execução.

## Sete decisões de visual/external

Em [external.rs](../../../src/core/app/activity/visual/external.rs), GitNexus confirmou os consumidores declarados nos sete registros. A conferência de origem distingue as condições usadas pelo Core.

- `authenticate_with_digest` (10) serve `admitted`. `from_profile` (31) também serve `install_received` e aplica a política de instalação ao relatório. Já `authenticate_opening` (19), usado por `external_app_with_data`, passa pelo perfil de abertura e autentica os splits.
- `bind_signed` (40) verifica esquema e correspondência com exatamente um signatário antes de `bind` (53). Este reconstrói a identidade e os processos declarados, e também é chamado pelo worker. O ponto de convergência preserva a diferença de responsabilidades.
- `check_regime` (75) serve `launch_request` e `launch_installed`. A recusa depende simultaneamente de aplicativo externo e regime com SystemServer.
- `bind_installed_worker` (89), reexportado para `launch` e `run`, exige arquivo regular de um vínculo dentro do limite, relê o APK com versão conferida, confronta o digest e extrai a identidade. O supervisor responde pelos outros APKs.

Concordância com dono Core. O caso comum `R247-SNAP1` em [cases.tsv](../../../tests/reconstrucao/cases.tsv) trata do offset e da versão da leitura no último caminho. O recibo por si só deixa em aberto as verificações de esquema, signatário, splits e regime. Lacuna comunicada ao coordenador.

## Recibos de leitura e de transporte

**Palavras.** No recorte de `R241-LW3` em [linux_words.py](../../../tests/reconstrucao/linux_words.py), a delegação de 19 leituras adicionais compreende 12 campos de 64 e sete de 32 bits sem sinal. Permanecem locais as conversões de sinal, as máscaras e as condições de acesso do chamador. O recibo `50E6VfSG` registra o vermelho e `gp5DUmqV` registra dez testes aprovados incluindo os pilotos dependentes. A comparação de expressões extraídas com inteiros Python exercita desalinhamento e ordem de bytes. O alcance é o das expressões e dos pilotos selecionados.

**Capacidades em e64487e5.** Os usos diretos em [options.rs](../../../src/subsystems/linux/sockets/options.rs#L51) completam a lacuna das chamadas no grafo. Linux lê a ausência como 212.992 e só envia ao host um valor positivo, após limitar, dobrar e aplicar o mínimo de cada sentido. INET reutiliza o padrão e mantém sua própria transformação do valor guardado. [PacketStream](../../../src/platforms/macos/packet_stream.rs#L105) reserva zero para ausência. No envio, a trava protege a operação física e o valor observado é publicado após o sucesso. Na recepção só se guarda a capacidade. O piso físico do quadro é independente da leitura pelo convidado. `NonZeroI32` exclui zero, enquanto os mínimos no único chamador excluem negativos.

- [R241-PKT1](../../../tests/reconstrucao/socket_holds.py) confronta os dois sentidos, o padrão inicial, os limites de i32, zero, 64, 129, 1025 e o teto. Após os vermelhos `tCFvTiZk` e `b4FPgHqM`, os recibos `ZyQST3Ki` e `51LwTwHa` registram oito casos aprovados em cada passagem. A cobertura dos ramos de INET permanece parcial.
- [R241-PBUF1](../../../tests/reconstrucao/packet_cost.py) separa a configuração do transporte simulado da política Linux. O recibo `vFHlakk9` mostra E0308 e `tg3SNb2o` um caso aprovado. A falha injetada preserva o valor anterior. O recibo nativo `kJhYrJLi` registra 27 aprovados e 1.572 filtrados. Conferência documental sem reexecução.

## Dez criações de Subsystems e uma primitiva de Platforms

Confrontei cada introdução com o histórico da declaração no arquivo atual. A consulta de `page_segments` inclui o parâmetro de vida explícito. Os nove consumidores de `place` e os dois caminhos de `open` aparecem no GitNexus. As referências a `read_source`, `observed` e `on_volume` foram confirmadas também na fonte.

| Introdução | Declaração | Fronteira verificada |
| --- | --- | --- |
| 48a2c7d1 | [inspect](../../../src/subsystems/environment/container.rs#L133) | `validate` entrega os mesmos bytes e digest à inspeção. |
| 48a2c7d1 | [container_package](../../../src/subsystems/environment/manifest.rs#L75) | Orçamento do componente e gramática são combinados em cinco consumidores. |
| 0ff4ee7a | [page_segments](../../../src/subsystems/execution/elf/mod.rs#L258) | `aligned_copy` e `finalize_compat_4k_protections` percorrem páginas em ordem. O avanço descarta intervalos terminados no limite inferior e exclui inícios no limite superior. |
| f6258dee | [read_source](../../../src/subsystems/linux/descriptors/io.rs#L127) | `file_syscalls/io.rs` 79 consulta a tabela e recebe a fonte após recusa de O_PATH e classificação de espera. |
| f6258dee | [place](../../../src/subsystems/linux/descriptors/opening.rs#L154) | A reserva precede a criação do nome pelo número escolhido. As nove rotas inserem conteúdo e flags pelo mesmo mecanismo. |
| f6258dee | [place_transaction](../../../src/subsystems/linux/descriptors/opening.rs#L467) | `open` 481 e 488, para acesso SELinux e rótulo de criação, usam os mesmos flags e tradução de EMFILE. |
| f6258dee | [observed](../../../src/subsystems/linux/descriptors/volume/opening.rs#L174) | `volume_watch` 506 obtém metadados após passagem, permissão de leitura e verificações READ e GETATTR. |
| f6258dee | [on_volume](../../../src/subsystems/linux/descriptors/volume/opening.rs#L443) | `unowned.rs` 239 e `metadata.rs` 190 propagam o erro antes do teste de presença. [descriptor_placement.py](../../../tests/reconstrucao/descriptor_placement.py) distingue ausência, presença e caminho recusado. O recibo `LnefiCDT` contém dois testes aprovados. |
| f6258dee | [sysinfo](../../../src/subsystems/linux/runtime/mod.rs#L29) | O despacho chama Linux, que mantém os diagnósticos e decide se escreve no destino. |
| f6258dee | [system_information](../../../src/subsystems/linux/runtime/mod.rs#L52) | A conversão de cargas em ponto fixo e a representação de 112 bytes pertencem ao ABI Linux. |

A nova [load_average](../../../src/platforms/macos/process/mod.rs#L677) recebe uma amostra do host e entrega as três cargas somente com retorno igual a três. [HLOAD1](../../../tests/reconstrucao/host_load_average.py) simula −1, zero e contagens de um a três, com recibos `JtGfI2kB` e `xDOP9mWr`. [SYSINFO1](../../../tests/reconstrucao/linux_sysinfo.py) verifica o destino, os bytes da resposta e a ausência de escrita nas falhas, com recibos `rMxLkoXx` e `HfqukF97`. Cada verde contém um teste. A separação mantém a operação do Darwin em Platforms e as decisões do convidado em Linux.

## Direção das chamadas de PacketStream

O primeiro recorte de `fase_platforms.tsv` confundia alguns métodos chamados com consumidores. Encaminhei a correção ao dono. Em [packet_stream.rs](../../../src/platforms/macos/packet_stream.rs#L127), `send` chama `send_files`, que divide `send_record` com `try_send_record`. A recepção simples chama `receive_record`. As entradas externas abaixo complementam o grafo.

- [LMKD](../../../src/subsystems/android/lmkd/clients.rs#L80) usa `receive` em `command` e `send` em `reply`. [Pacotes Linux](../../../src/subsystems/linux/sockets/packets.rs#L40) usam `send_files`, `receive` e `receive_record` em 40, 70 e 251. A chamada em `sockets/mod.rs` 248 tem receptor Connected.
- [Vsync](../../../src/subsystems/android/display/vsync/subscriptions.rs#L181) usa `try_send_record` em `serve`. O descarte de BitTubeSender e [endpoints](../../../src/subsystems/linux/sockets/endpoints.rs#L529) usam `shutdown`.
- [submit_parcel](../../../src/subsystems/linux/binder/submission.rs#L114) e [add](../../../src/subsystems/android/display/window_session/creation.rs#L279) usam `export_channel`. Os controles locais em `packet_stream.rs` 308–329 distinguem exportação de canal e envio de descritores.

## Delta de consumidores de Shared

GitNexus em 649fecb6 registra 522 relações CALLS com alvo em Shared. Frente às 521 de a3ed6689, a única relação adicional é `linux/procfs.rs::gzip_stored` para `crc32`. O alias `read_u64` em `linux/sockets/mod.rs` continua sendo uma importação com chamadas verificadas na fonte.

Os deltas d140a2ce e ffc19410 acrescentaram 22 expressões em dez métodos. Contando cada par de chamador e leitor uma vez, há 12 relações a confirmar na reindexação do grafo.

| Leitor | LW2 em d140a2ce | LW3 em ffc19410 | Relações pendentes |
| --- | --- | --- | --- |
| `u16_at` | poll × 1 | — | 1 |
| `u32_at` | — | drawing, get, control, bind_uevent e message_of × 1 cada, ioctl × 2 | 6 |
| `u64_at` | entries × 2 | ioctl e sigaltstack × 2 cada, control e sigaction × 4 cada | 5 |

Os dois métodos que acessam larguras diferentes são `linux/binder/ioctl.rs::ioctl` e `linux/network_config.rs::control`. A conferência na fonte permanece válida para os arquivos observados. O campo `pending_consumers` reserva as relações até confrontá-las com o grafo atualizado.

## Dezenove decisões de identidade de instalação

Em [installation_identity.rs](../../../src/core/app/activity/visual/installation_identity.rs), o cruzamento com GitNexus exigiu conferir na fonte os receptores homônimos, os usos por nome qualificado e a função local aninhada. Seguem as decisões do recorte 300–318.

| Declaração | Consumidor e decisão |
| --- | --- |
| identity 26 | `verify_receipt` em pending.rs 72 e `install` em 288 e 300 recebem a projeção emprestada do pacote. A aresta de `check_volume` no grafo confundiu o método com a [função livre](../../../src/core/app/activity/mod.rs#L44) que recebe um diretório. |
| from_inventory 37 | `verify_receipt`, `verify_pending_app` e `install` usam a construção sem exceção de signatário. |
| from_inventory_for 43 | `from_inventory` e `external::bind` fornecem a política de signatário e os dados da versão e do SDK. |
| check 66 | `new` e `parse` usam a validação sem exceção. |
| check_for 70 | `check` e `from_inventory_for` combinam os limites de pacote, launcher, versão, SDK, nomes reservados e digest. |
| filename 83 | `read_source_copy` em pending.rs 15 e `install` em 275 usam o mesmo nome para ler e publicar a cópia APK do pacote. |
| hex_digest 88 histórico | Em `f4b92f86^`, comprimento de 64 bytes e alfabeto 0–9 e a–f. [hex](../../../src/core/foundation/identity.rs#L22) chama `hex_text` com 64 desde a consolidação f4b92f86. Os três usos do alias são `check_for`, `new` e `parse`. A dependência da reexportação Android é uma questão separada de política. |
| launcher_record 110 | `publish`, `rebind` e `reopen` exigem o mesmo vínculo de dono, inode e digest. |
| publish 125 | [create_admitted](../../../src/core/app/activity/visual/recovery.rs#L212) publica sem substituir. A chamada de `rebind` em 156 é a `private_files::publish`. O nome do consumidor no registro foi encaminhado para correção. |
| keep 132 | `prepare_runtime` em recovery.rs 158 tolera somente a ausência na transferência. |
| rebind 141 | `restore_runtime` em recovery.rs 111 preserva ausência, aceita igualdade e verifica o prefixo antes de substituir. |
| volume_prefix 150 | A função aninhada de `rebind` separa pelo último espaço, preservando a parte do volume. |
| reopen 168 | `open_with_preverified` em reservation.rs 128 exige igualdade integral quando há registro. Tanto aqui quanto em `rebind`, `read_origin` limita a leitura a 160 bytes. |
| check_volume 183 | `launcher_record` e `native_fresh_settings` confrontam identidade e inode. |
| new 203 | [install](../../../src/core/app/activity/visual/pending.rs#L304) exige um signatário, candidato válido e inode não nulo. |
| check_signature 227 | `new` 223, `verify_pending_app` 165 e `install` 309 recusam promoção de legado e confrontam digest, signatário e esquema. A coluna de consumidores foi corrigida em b4679770. |
| check_installed 254 | `verify_receipt` em pending.rs 71 verifica aplicativo, dono, inode e signatário. A comparação de esquema é condicional à origem nativa. |
| record 273 | `install` 305 publica a forma canônica que `parse` volta a produzir para confronto. |
| parse 302 | `verify_receipt` 48 distingue AETP1 com 11 campos e AETP2 com 14. Rejeita campos excedentes, inode zero e qualquer diferença na reserialização. |

O recibo `llMMuqNw` do binário já compilado registra três aprovações e 1.596 testes filtrados. Os controles exercitam a mesma geração de aplicativo autenticado, diferenças de dono, código, perfil ou certificado, e preservação de recibo legado. A conferência não atribui a esses três casos execução de todas as operações de recuperação do launcher.

## Doze criações de Platforms e Interfaces

O cruzamento de GitNexus com os originais e os pais dos commits confirmou os consumidores registrados. Uma divergência de origem em `entries_matching` foi encaminhada ao dono. Os doze registros consultados estavam sem ID de prova na coluna `tests`.

- Em [private_files/directory.rs](../../../src/platforms/macos/private_files/directory.rs), `entry_exists` (183, 2b67a380) traduz somente ausência em falso. `make_directory_if_missing` (321) admite AlreadyExists e `ensure_directory` (330) reabre o diretório mesmo nesse ramo. Ambos surgiram em ffc90edf.
- `visit_staged` (409) seleciona diretórios, procura posse exclusiva e ignora concorrência ou desaparecimento antes da visita. `entries_matching` (456) filtra entradas e o `drop` local (462) fecha o fluxo. Os três aparecem em f2d5629c. A revisão 24a9303c amplia a visibilidade de `entries_matching` para o crate.
- `open_component` (56), `remove_component` (72) e `unlinked_reader` (81) aparecem em fb786bdd. Os dois primeiros servem também `open_with` e `remove`. O último valida o componente, guarda o resultado da abertura, exige a remoção do nome e só então devolve o resultado para `readonly_clone` ou `readonly_snapshot`.
- Em [completion/mod.rs](../../../src/interfaces/cli/completion/mod.rs#L91), `open_profile` e `rewrite_profile` (f6258dee) atendem `uninstall` e `update_profile`. A edição exige arquivo regular e compara a versão com a do caminho antes de escrever caso o conteúdo mude. A conferência não exclui gravação concorrente posterior.
- [with_fixed_words](../../../src/interfaces/cli/natural/parser/mod.rs#L77), de d17e3660, atende sete parsers de comandos. Acima de cinco argumentos o parser recebe uma fatia vazia. Preservar a distinção entre esse comportamento e processar os cinco primeiros argumentos.

## Novas chamadas em Web e Binder

Em 22a80261 [Piece::decode](../../../src/subsystems/android/web/mod.rs#L77) passou a ler cinco palavras de 32 bits nos deslocamentos 0, 4, 8, 12 e 16 depois de obter o cabeçalho completo. A chamada de `Pages::receive` foi confirmada no grafo. A nova relação de `decode` com `u32_at` está pendente de reindexação. O caso `R241-WP1` registrou vermelho `ofVKJinK` e verde `ZsKdi9Dl` com três testes aprovados.

Em 8910fc7e os leitores substituíram 18 expressões de conversão em Binder. A expansão dos dois fechamentos locais resulta em 23 chamadas no código atual. No [cliente](../../../src/subsystems/android/binder/context_transport/client.rs#L294), `receive_parcel` lê quatro valores de 64 bits e cinco de 32, repetindo o campo de flags para a carga. `node_counts` lê dois de 32 bits. No [endpoint](../../../src/subsystems/android/binder/context_transport/endpoint.rs#L373), `run_endpoint` contém seis leituras de cada largura. Os cinco pares de chamador e leitor aguardam confronto com o grafo. No recibo `nbroWkvd` o caso `R241-BF1` passou após o vermelho `6CzGR3Ga`. O conjunto de seis terminou com quatro erros E0425 em KIB no extrator de transporte.

Após a correção do extrator, o recibo `Bh76Hm2W` registra quatro testes aprovados. A abertura do Context Mode por stdio encontrou bloqueio do banco na limpeza do projeto. A mesma consulta pelo servidor MCP já conectado retornou o recibo sem alteração de configuração.

## Representação hexadecimal

[hex_text e hex](../../../src/shared/algorithms/digest.rs#L101) surgiram em Foundation em f4b92f86 depois da fila original. A comparação dos dois corpos com a versão anterior à transferência confirmou igualdade textual. Há uma criação suplementar por destino em Shared. Às três origens históricas iniciais somou-se `android/package/signature/verifier.rs#260:25#hex_digest`. O corpo em `48a2c7d1^` usava o mesmo limite de 64 bytes e o mesmo alfabeto minúsculo. Os quatro registros de consolidação permanecem em Core e Subsystems. [phases.py](../../../tools/architecture/phases.py#L97) permite uma criação com múltiplas consolidações e exclui criações da contagem de decisões históricas.

**Fronteira.** A [política](../../../tools/architecture/policy.tsv) permite a Foundation e ao Android importar Shared. A reexportação Android anterior importava Foundation fora dessa lista. As duas fachadas preservam os nomes. Manter UUID na Foundation conserva a gramática de segmentos. No próprio Shared, `parse_digest_hex` aceita maiúsculas, converte para bytes e depende de configuração de compilação. Sua interface e o processamento de assinaturas permanecem inalterados. Os três donos e o coordenador concordaram com a separação. Platforms confirmou que nonce e UUID do host permitem maiúsculas.

**Alcance.** Em 649fecb6 o impacto GitNexus até três níveis foi baixo para cada predicado. Para `hex_text` retornou dois consumidores diretos e 15 atingidos. Para `hex`, três diretos e dez atingidos, com oito chamadas descartadas na indexação. O resultado combinado de `detect_changes` abrangeu 26 arquivos e um fluxo de Binder. A verificação dos alvos novos depende do grafo atualizado. A leitura das importações e chamadas encontrou os seguintes pares efetivos.

- `hex_text` recebe chamadas de `hex`, `uuid_text` e [manifest::take](../../../src/subsystems/environment/manifest.rs#L332), este com largura 32.
- `hex` atende três métodos de identidade em Core, dois de admissão Android, dois de manifesto por chamada direta e sete pelo [alias hex_digest](../../../src/subsystems/android/package/signature/mod.rs#L26). Dois outros métodos passam a função como argumento. [configuration::digests](../../../src/core/services/configuration.rs#L131) entrega o predicado a `texts` para signatários e chaves de ferramentas. [manifest::take](../../../src/subsystems/environment/manifest.rs#L349) entrega o predicado a `list` para a linhagem e os signatários. Há 16 consumidores lógicos, incluindo `parse_verified` uma única vez apesar das três chamadas.

**Prova.** [R241-HEX1](../../../tests/reconstrucao/shared_hex.py) extrai os dois corpos reais sem carregar dependências do algoritmo de digest. Vermelho `212502.YBCUgwrx` por ausência de `hex_text` no destino, verde `212637.mDpLgoUn` com um teste aprovado. O piloto confere limites de largura, vazio, letras maiúsculas, sinais, espaço, quebra de linha, byte nulo e caracteres não ASCII de mesmo comprimento total em bytes. Dez pilotos de Foundation dependiam de extração ou inclusão do módulo anterior, distribuídos entre os responsáveis de Core e Subsystems.

Os predicados e suas reexportações foram publicados em f272f208. A localização foi conferida em 101 e 109 de digest.rs. A reconciliação de consumidores permanece aberta para a próxima indexação.

## Conferência do recibo 362fcb49

Em `phases.json`, uma lacuna de pares na movimentação de `inet::available` e 12 campos de teste vazios em criações de Platforms e Interfaces. Encaminhei ao dono as referências abaixo, conferidas contra [cases.tsv](../../../tests/reconstrucao/cases.tsv) e as fontes dos casos. São vínculos de cobertura e não representam execuções novas.

| Origem | Caso aplicável e limite |
| --- | --- |
| entry_exists | R247-ENTRY1 em [directory.rs 534](../../../src/platforms/macos/private_files/directory.rs#L534) distingue ausência, vínculos e erros. |
| make_directory_if_missing e ensure_directory | R247-DIR2 em directory.rs 619 verifica que a criação mantém as conferências. R247-DIR1 e R247-DIR3 usam extração. |
| visit_staged, entries_matching e Drop de Stream | R247-RCV2 em directory.rs 564 exercita a enumeração real e liberação do bloqueio por visita. [R247-RCV1](../../../tests/reconstrucao/recovery_scan.py#L56) substitui a enumeração por um dublê. O exercício indireto do descarte não mede vazamentos. |
| open_component, remove_component e unlinked_reader | [R251-PO3](../../../tests/reconstrucao/private_objects.py#L171) lê o clone, provoca erro no componente e chama o leitor com nomes inválidos. |
| open_profile e rewrite_profile | [R252-CLR4 e R252-CLR5](../../../tests/reconstrucao/cli_repeats.py#L187) passam por remoção e substituição concorrente do perfil. |
| with_fixed_words | [R252-CLR2](../../../tests/reconstrucao/cli_repeats.py#L97) traduz entradas de show, check, verify, uninstall e inspect. O caso não cobre todas as aridades. |

**Primitivas do host.** Em 33be0a6c, `fd_events::available` trata o retorno −1 e preserva o erro. `pipe_has_data` projeta a contagem em booleano. [R241-FION1](../../../tests/reconstrucao/descriptor_available.py) passou em `SnPHCKJt` após `fPQpFAIc`. Os usos da reexportação incluem `unix_stream.rs` 206 e `linux/descriptors/io.rs` 285. Em 22a80261 o wrapper `open_settings` permaneceu somente em testes. `R241-WSET1` passou com o teste de folha no recibo `X0BKkE2i` após E0308 em `4DgvGrl1`. Em 03e08705 [system_roots_pem](../../../src/platforms/macos/trust_store.rs#L3) preserva caminho fixo e erro de leitura. O Android mantém `named` e o caminho de referência da fixture. `R241-HROOT1` passou em `UfVeWW1W` após `UgbsMJYQ`.

**Escolhas de permissão.** A comparação do grafo com [permission_choices.rs](../../../src/core/app/activity/visual/permission_choices.rs#L49) revelou consumidores de `Decisions::load` em `describe` (49), `session_choices` (85 e callback em 88) e [neighbors::permissions](../../../src/core/app/activity/visual/neighbors/identity.rs#L63). `Decisions::update` aparece em `session_choices` (90) e `decide_permissions` (165). Referências encaminhadas a Subsystems. A função de leitura armazenada para uso posterior conserva o diretório capturado.

**Roteamento.** A consulta `ctx_doctor` após bloqueio do banco durante a sincronização terminou com falha de chamada. As consultas delimitadas pelo servidor local stdio voltaram a responder. Nenhuma configuração ou integração foi modificada.

## Recorte 319–333 do Core e leituras de netd

Em [launch.rs](../../../src/core/app/activity/visual/launch.rs), `launch_visual` (4) é fachada pública sem chamada interna localizada e fornece regime padrão e logs desligados. `launch_visual_with_logs` (7) decide o ambiente implícito. `launch_in` (18), também usado pela CLI e por `open_or_show`, determina o modo e a janela interativa. `launch` (31) encaminha sem seleção prévia. `launch_request` (48) recebe também as chamadas de `control.rs` 25 e `profiling.rs` 94, ausentes no recorte de arestas do GitNexus. A janela é validada antes da bifurcação. A decisão explícita de política em 83 está dentro do ramo de container. Neste caminho a recuperação ocorre depois de `launch_installed` retornar. Nos demais, precede a resolução de `subject` e o exame do regime. A diferença foi encaminhada ao coordenador.

Em [mod.rs](../../../src/core/app/activity/visual/mod.rs#L88), `deref` (88) empresta a fatia do vetor ou mapeamento mantido por ApkBytes. `list_apps` (154) combina o catálogo e o estado da instalação para `apps::run`. Em [provision.rs](../../../src/core/app/activity/visual/provision.rs), `install_visual` (4) delega ao container com as opções padrão, enquanto `prepare_stopped` chama a instalação pendente.

| [pending.rs](../../../src/core/app/activity/visual/pending.rs) | Verificação |
| --- | --- |
| read_source_copy 13 | Lê o arquivo da cópia, confere o digest e atende `verify_pending_app`, sua função local `check_current` e `install`. |
| reject_pending 23 | Recusa o recibo ainda pendente nos caminhos de perfil e resolução sob reserva. |
| reject_launcher 30 | Impede a coexistência de launcher durante a verificação e a publicação da instalação pendente. |
| verify_receipt 42 | Confronta pacote, metadados, identidade do diretório e volume, dispositivo e estado pendente. Usado pela listagem, verificação, reconferência e instalação. |
| list_pending_apps 91 | Ignora diretório ausente e reservas concorrentes ou desaparecidas. O filtro precede a cópia dos nomes usados pela CLI. |
| verify_pending_app 138 | A CLI solicita verificação sob reserva. A função relê o APK, reinspeciona a assinatura e confere de novo o recibo e os bytes na operação local. |
| install 240 | Publica o recibo no diretório de preparo e relê identidade e prova antes da renomeação. Depois confere dono, vínculo de volume e sincroniza o diretório. |

O recibo `bUJTllS1` registrou quatro aprovações e 1.595 testes filtrados. Os casos cobrem a origem de Settings e seu volume, a recusa de admissão por registro pendente, a seleção antecipada de entradas e a reversão vinculada ao inode de preparo. Não demonstram execução completa das quinze operações.

Em 1fa9db6e [Request::decode](../../../src/subsystems/android/netd/control.rs#L128) recebe 17 bytes após `read_exact` no endpoint. Há três leituras de 64 bits nos deslocamentos 1 e 9, sendo o segundo usado em dois ramos, e duas de 32 nos deslocamentos 9 e 13. [named](../../../src/subsystems/android/netd/certificates.rs#L29) lê quatro bytes no início de uma sequência fixa de 16. Os dois pilotos de campos `R241-NETD1` e `R241-NETD2` passaram em `5BHblTII` após o vermelho `kcz4Gexl`. O segundo usa sequência controlada. A cobertura de nomeação independe do cálculo do digest nativo.

## Três criações de Core e conferência dos vínculos

- [read_origin](../../../src/core/app/activity/visual/installation_identity.rs#L160), introduzida em e4b0de10, é chamada por `rebind` e `reopen`. A leitura limitada a 160 bytes trata NotFound como ausência e propaga os outros erros. [R247-DC3](../../../tests/reconstrucao/display_catalog.py#L247) extrai o trecho que contém os três métodos e usa um dublê para gerar o registro.
- Em 24a9303c [pending_package e pending_directories](../../../src/core/app/activity/visual/pending.rs#L76) passaram a distinguir a regra de pacote da seleção de diretórios. `list_pending_apps` aplica ambas. `verify_pending_app` reutiliza a regra de pacote. O caso `R247-PEND1`, aprovado em `bUJTllS1`, exercita a filtragem em 373 e os nomes permitidos e reservados a partir de 375.

No confronto posterior do recibo 362fcb49 com os registros de Interfaces e Platforms, os 12 campos de teste continham as referências identificadas acima. A movimentação de `available` passou a identificar Platforms e Core entre os donos consultados. Esta leitura verifica a correção das colunas. A decisão de aceite cabe ao próximo relatório incremental.

## Grafo 09d18492

O coordenador exportou `target/aet241-shared-09d18492.tsv`. Após encerramento do transporte do cliente, repeti a consulta pelo servidor GitNexus MCP local em stdio. Os cinco símbolos de destino existem. Das 53 triplas distintas, três não tinham origem identificada e cinco eram internas a Shared fora do recorte. As outras 45 coincidiram integralmente com o arquivo. O confronto usa leitor, nome do chamador e arquivo, preserva `hex → hex_text` e inclui os dois fechamentos `word` no respectivo método exterior. A consulta sem filtro de tipo para o chamador não revelou triplas externas adicionais.

| Destino | Novos pares conferidos na fonte | Vistos no grafo | Faltas novas | Faltas do conjunto anterior |
| --- | ---: | ---: | ---: | ---: |
| u16_at | 1 | 0 | 1 | 10 |
| u32_at | 12 | 11 | 1 | 12 |
| u64_at | 8 | 7 | 1 | 7 |
| hex_text | 3 | 2 | 1 | 0 |
| hex | 16 | 3 | 13 | 0 |
| Total | 40 | 23 | 17 | 29 |

**As 17 faltas novas.** A fonte mostra `fd_events::poll` para u16, `run_endpoint` para u32 e u64 e `manifest::take` para hex_text. Para hex o grafo só encontrou os três consumidores de installation_identity. Faltaram `bind_session`, `registry::row`, `manifest::{parse,splits,take}`, `configuration::digests`, `contents::{examined,remember}`, `cache::{read_cached,write_cached}` e `verifier::{verify_file_with_digest,verify_snapshot_cached,parse_verified}`. As chamadas intermediadas pelos argumentos de `list` e `texts` foram contadas uma vez por consumidor. Os dois fechamentos visíveis de u32 são de `ashmem::drawing` e `web::Piece::decode`.

**As 29 faltas anteriores.** Das 51 relações externas de leitura do grafo 649fecb6, 22 reapareceram. Os sete arquivos com as outras 29 têm o mesmo identificador de conteúdo em ambas as revisões. A busca em cada corpo e no fechamento `value` de theme.rs confirmou a presença das chamadas abaixo.

| Arquivo em subsystems | u16_at | u32_at | u64_at |
| --- | --- | --- | --- |
| android/package/icon/mod.rs | resolve | — | — |
| android/package/resource_table.rs | complex_entries, entry, entry_value | complex_entries, entry, entry_value, strings, types | — |
| android/package/theme.rs | version | value | — |
| execution/elf/dynamic.rs | — | — | parse_dynamic |
| execution/elf/headers/layout.rs | executable_sections, expected_sizes, parse_header, read | exec_scanners, executable_sections, parse_header, parse_with_granularity | exec_scanners, executable_sections, parse_with_granularity, read |
| execution/elf/relocations.rs | — | — | parse_rela |
| execution/elf/symbols.rs | read_symbol | gnu_lookup, read_symbol | read_symbol |

Os 46 pares ficam pendentes de confronto após a reconstrução integral. A fonte comprova uso mesmo sem aresta no grafo parcial.

## Provisionamento e recuperação do Core

No grafo 09d18492, faltam os métodos de [provision.rs](../../../src/core/app/activity/visual/provision.rs). A inspeção dos usos qualificados e reexportados confirmou as cinco decisões do arquivo.

- `prepare_stopped` (10) lê a origem solicitada pela CLI e chama `pending::install`. `provision_quickcore` (17) atende `create_admitted`, conserva o atributo debuggable e prepara o código para o volume.
- `with_code` (37) serve `provision_quickcore` e `replace_code`, repassando aplicação e imagem ao consumidor. `provision_native` (58) serve `provision_quickcore` e a instalação pendente de pending.rs 284. `with_product` (83) serve esse preparo nativo e `replace_code` em update.rs 123.

Em [recovery.rs](../../../src/core/app/activity/visual/recovery.rs), confrontei os oito pontos com os consumidores.

- `create` (5) mantém a reserva ao chamar `create_admitted` e retirar a árvore temporária. `prepare_installed` (19) é chamado por `launch_installed` e `install_received`. A chamada de `prepare` (31) também pode vir de `launch_named`.
- `stage` (47) prepara o nome relativo tanto para `restore_runtime` (78) quanto para `prepare_runtime` (127). O primeiro preserva a concessão durante a restauração e o segundo transfere o volume depois de conferir a identidade. `create_admitted` (167) escolhe o preparo para o regime em uso e atende `create` e `prepare_runtime`.
- `finish_runtime` (55), introduzido em 7240934a, recebe o resultado de ambos os caminhos em 122 e 164. Se o preparo for positivo, renomeia e sincroniza o pai. Se a renomeação já teve sucesso, falha de sincronização é propagada sem tentar remover a árvore publicada. Nos demais resultados remove o estágio pelo descritor.

No recibo `cxIz9haW`, dois testes aprovados. [R247-DIR3](../../../tests/reconstrucao/private_directory.py) usa os corpos de `finish_runtime` e `prepare_runtime` com dublês e não executa `restore_runtime`. [R247-DC3](../../../tests/reconstrucao/display_catalog.py#L247) cobre o caminho de origem descrito acima.

## Delta de Binder posterior ao grafo 09d18492

Em d0f5bc91, seis métodos acrescentaram nove pares de chamador e leitor. O conjunto fica separado dos 46 pares a reexaminar no grafo anterior. Nos [quadros de saída](../../../src/subsystems/android/binder/bridge/outgoing.rs), `outgoing` e `submit` usam ambas as larguras. O [leitor do cabeçalho](../../../src/subsystems/android/binder/bridge/wire.rs) mantém `word` para u32. Em [rights.rs](../../../src/subsystems/android/binder/parcel/rights.rs), `file_offset` usa u32 e `translate_object` usa `word` e `long` para u32 e u64. Em [access.rs](../../../src/subsystems/android/binder/policy/access.rs), `access_vector` lê u32 em múltiplos de quatro. Preservar o vínculo dos fechamentos ao método exterior na nova consulta. [R241-BF2 a BF4](../../../tests/reconstrucao/binder_fields.py) integram o recibo `1JPuMz4U` de 13 aprovações.

## Grafo 1dcef85a

Depois da reconstrução integral `sfjmBtgd`, o MCP local do GitNexus confirmou a revisão 1dcef85a. Repeti a consulta por triplas distintas de destino, chamador e caminho. Das 102 triplas, 16 eram internas a Shared fora do recorte. As outras 86 incluem todas as 45 de 09d18492, as 29 anteriores que haviam desaparecido, as três relações de `poll` e `run_endpoint` e as nove de Binder posteriores. Para as funções locais de Binder, `word` em wire.rs corresponde a `Frame::read`, enquanto `word` e `long` em rights.rs pertencem a `translate_object`.

| Destino | Pares esperados após Binder | Vistos | Ausentes no recorte inicial | Ausentes adicionais por busca na fonte |
| --- | ---: | ---: | ---: | ---: |
| u16_at | 16 | 16 | 0 | 0 |
| u32_at | 41 | 41 | 0 | 0 |
| u64_at | 24 | 24 | 0 | 5 |
| hex_text | 3 | 2 | 1 | 0 |
| hex | 16 | 3 | 13 | 0 |
| Total | 100 | 86 | 14 | 5 |

As 14 lacunas de representação hexadecimal continuam sendo as mesmas discriminadas em [09d18492](#grafo-09d18492). A comparação das referências diretas e dos aliases com a fonte acrescentou cinco usos de u64_at ausentes desde o grafo anterior, elevando a 105 o total conhecido e a 19 os pares pendentes. Uma consulta adicional por `read_u64` e `u64_at` encontrou o chamador `message` de sockets/mod.rs e deixou de fora o homônimo de packets.rs.

- [packets::message](../../../src/subsystems/linux/sockets/packets.rs#L166), [rights::decode](../../../src/subsystems/linux/sockets/rights.rs#L113), [inet::set_option](../../../src/subsystems/linux/sockets/inet/options.rs#L160) e [inet::message_of](../../../src/subsystems/linux/sockets/inet/messages.rs#L172) usam o alias `read_u64` importado por Linux.
- [lifecycle_array](../../../src/subsystems/execution/elf/dynamic.rs#L239) usa o leitor em `matches!`, no caminho sem relocação.

A reconstrução também mostrou as chamadas de `roots` para `system_roots_pem` e de `ending` e `ProcessIdentity::usage` para [read_v4](../../../src/platforms/macos/process_usage.rs#L4). No recibo `QrmgATLS` um caso de `R241-V4H1` passou após E0425 em `YBUSIDrK`. A obtenção do erro imediatamente após a operação permanece no leitor e a decisão de identidade continua no chamador.

Em provision.rs o grafo completo reconheceu entradas da CLI e chamadas internas. A fonte ainda complementa quatro relações ausentes em CALLS. São `create_admitted` para `provision_quickcore`, `replace_code` para `with_code` e `with_product`, e `pending::install` para `provision_native`.

## Cinco criações de Subsystems

As introduções foram conferidas no histórico de cada declaração. O grafo reconstruído confirmou cinco relações de entrada. A fonte complementa uma chamada por referência de função.

- Em 5b1e2501, [activate_artd](../../../src/subsystems/android/binder/context_transport/mod.rs#L128) atende `supervise_observed` em 608. Em f6258dee, [reject](../../../src/subsystems/android/netd/mod.rs#L216) centraliza a recusa nas três ramificações de `Reporter::answer` em 238, 251 e 257.
- Em [inode.rs](../../../src/subsystems/android/inode.rs), `has_guest_metadata` (12, 086013a8) informa presença a `app_writer`, mesmo se o atributo estiver malformado. `fields` (59) e `verify` (79) surgiram em 9be7b0c4. O grafo liga `fields` a `decode` e `verify` a `verify_identity`. A chamada em 83 via `and_then(Self::fields)` requer inspeção direta. A gramática de UID, GID, modo e rótulo pertence ao Android. [R241-INODE1](../../../tests/reconstrucao/inode_identity.py) passou em `uXGQsfoI` com leitura de atributo simulada. O controle distingue ausência, conteúdo inválido, divergência de identidade e falha de leitura.

## Leitura de APK e conclusão de operações

**Limite do pacote.** Em c8cb1933, [read_apk_prefix](../../../src/subsystems/android/package/inspection/file.rs#L34) recebe a capacidade inicial e conserva o byte sentinela após o limite do APK. Não há leitura equivalente em Shared. `read_stream` converte o erro de leitura e aplica a regra de tamanho. [installed](../../../src/core/app/activity/visual/update.rs#L79) mantém o cálculo do digest e a confirmação do pacote antes do perfil. [verify_file_with_digest](../../../src/subsystems/android/package/signature/verifier.rs#L175) preserva o caminho de cache, a posição inicial e a reserva pela extensão já validada. O consumidor ainda valida o comprimento final. [APKR1 e APKR2](../../../tests/reconstrucao/apk_prefix.py) distinguem prova em limite reduzido e conferência textual da ordem das chamadas.

**Recibos de APK.** O vermelho `DvUws5IV` precede a extração. Os recibos intermediários `H7EzcCfc` e `NifqywuH` registram divergências nos controles históricos de corpos dos métodos. Em c8cb1933, [package_records.py](../../../tests/reconstrucao/package_records.py#L29) confere individualmente cada método revisado, conserva a contagem e o hash do conjunto restante e exige a lista exata de imports de constantes. O recibo `PW5uNREN` registra oito testes aprovados. A conferência dos hashes verifica o conteúdo aceito e não substitui controles comportamentais da leitura.

**Responsabilidade de conclusão.** O [plano 122–124](../../../tasks/241-reconstrucao-core.md#L95) consolida em Core uma confirmação de uso único e conserva os prazos e a tradução de desconexão nos chamadores. A [segunda onda](core_onda2.md#L1494) também registra uma política de supervisão. O primeiro pânico invalida o resultado, seguido na precedência pelo erro da operação e pelo primeiro erro de monitor na ordem do protocolo. Os participantes precisam ser recolhidos mesmo após falha. A garantia se enquadra em [core/contracts](../../../RULES.md#L22). A proposta inicial de hospedar em Shared foi revista com base nesses requisitos e discutida com Subsystems, Interfaces e coordenação. Uma implementação em `core/contracts/completion.rs` permite atender Android e Core sem ampliar a dependência de Android sobre Foundation. A entrega de LaunchSlot por geração é distinta e permanece em Foundation.

O estudo de impacto encontrou seis consumidores de produção. `receive_once` atende a abertura de companheiros, a autorização visual, o encerramento da telemetria e a confirmação do compositor. `MonitorResults` atende a coleta de monitores do Core e a supervisão observada do Binder. O módulo Core é privado em lib.rs. A mudança deve preservar visibilidade interna e compilação sem ativar features adicionais.

Os extratores de `collect_scoped` aparecem em R248-DIR1, R248-OBS4 e R248-BDM4. R249-BC1 inclui o trecho de conclusão de Binder. R248-CAR1 usa a declaração LAUNCH_SLOT de visual_request.py e extrai o recebimento de companions.rs. Os pilotos de captura incluem a sessão real. A montagem de R247-PI2 exigiu atenção por acrescentar uma segunda declaração de contracts na mesma definição de Core. Os IDs de unidade R241-ACK1 e R248-SLOT2 exercitam respectivamente a confirmação e a entrega de LaunchSlot. A análise de dependências não antecipa o resultado da migração.

## Revisão da publicação 7fbee14a

Na comparação com o pai de 7fbee14a, [completion.rs](../../../src/core/contracts/completion.rs) preservou textualmente os corpos de `MonitorResults::{new,record,finish}`, `receive_once` e da prova de recebimento. Os seis consumidores passavam pelo contrato após a publicação. Android usa a direção autorizada por policy.tsv. A visibilidade segue interna ao crate e a declaração do módulo independe de features. O caso R241-ACK1 acompanha o novo caminho. LaunchSlot e R248-SLOT2 permanecem em Foundation.

- `OFXm86M9` falhou na ausência do contrato. [R241-CMP1 e R241-CMP2](../../../tests/reconstrucao/completion_contract.py) cobrem a precedência do resultado e os vínculos de consumo.
- `XPSLnL1z` registra duas aprovações de Binder. Em `uOqISBBa` passaram 13 de 15 casos. Os extratores de R248-OBS4 e R248-DIR1 falharam com E0433 por ausência do módulo Shared. `4F29n9Cz` registra as duas aprovações após o ajuste. O gerador de R247-PI2 agora acrescenta o recibo ao módulo contracts existente.
- `PNHqLdXL` registra 172 aprovações, 1.426 testes filtrados e um ignorado, `a_large_folder_is_queried_quickly`. A conferência de migração em `jD1Ai0uU`, de consumidores em `mCLy47tC` e do inspetor em `u5b7kPNQ` teve saída zero. A aresta consultada antes da mudança pertence ao grafo 1dcef85a. A nova localização foi conferida nos originais.

## Cobertura das linhas 117 a 177 do Core

Referência às linhas físicas do TSV com cabeçalho na linha 1, até 176 decisões. A linha 117 corresponde a `bind_installed_worker` nas sete decisões de visual/external. As linhas 118–136 estão na revisão das dezenove decisões de identidade, 137–151 no recorte 319–333, 152–154 nas três criações de Core e 155–167 na revisão de provisionamento e recuperação. As linhas 168–177 seguem abaixo.

| Método | Contrato e consumidores verificados |
| --- | --- |
| [splits::refused](../../../src/core/app/activity/visual/splits.rs#L12) | `authenticate`, `member`, `complete` e `read` usam InvalidInput. A relação do grafo com `replace_code` confundiu o método com a função local de update.rs 100, que usa PermissionDenied. |
| authenticate 27 | `approval::read` e `authenticate_opening` recebem as partes verificadas. Conjunto vazio retorna cedo. Há controle de quantidade, isolamento, nomes repetidos sem distinção de caixa e disponibilidade de código ARM64 se houver ABI. |
| member 67 | `authenticate` exige mesmo pacote e versão e rejeita componentes declarados. Divergência do conjunto de signatários percorre um caminho de erro distinto. |
| complete 102 | `approval::complete` confere tipos requeridos e existência de partes quando a base as exige. |
| read 136 | `approval::read` aceita arquivo avulso via `read_source`. Para diretório, a seleção retém uma sentinela de excesso, continua propagando erros de enumeração, ordena e exige base única. |
| of 190 | `with_code` recupera os mapas de partes admitidas e as bibliotecas de cada parte. |
| [update::settle](../../../src/core/app/activity/visual/update.rs#L14) | `restore_runtime` em recovery.rs 98 e `replace_code` usam a versão indicada nos registros do pacote para reconciliar as cópias. |
| leave_only 22 | `settle` filtra diretórios por nome e tipo e só retira versões antigas após conferir a base e as identidades de diretório. |
| installed 77 | `replace_code` obtém versão e assinatura do conteúdo instalado. A leitura está descrita no parecer de c8cb1933. |
| replace_code 92 | `restore_runtime` em recovery.rs 101 exige versão coerente, autorização de atualização e ausência de regressão. Prepara o código, publica o registro, reconcilia as cópias e limpa o cache de código nessa ordem. |

O recibo `gKgJafPD` contém os controles `a_split_must_be_of_the_same_app_version_and_signer` e `a_stopped_update_leaves_the_code_that_the_record_names`. Em `0vnVAKTf` passaram cinco casos de entradas visuais e aprovação. A conferência não generaliza os controles de diretório para todas as combinações de tipos de split.

## Propriedade do arquivo Java e do registro LMKD

Em b694217c a comparação de [VerifyApk.java](../../../src/subsystems/android/package/signature/VerifyApk.java) com o arquivo da CLI no pai do commit confirmou 3.338 bytes idênticos. No leitor Rust mudou apenas o caminho de inclusão. O nome de execução foi preservado. [R241-JAVA1 e R241-JAVA2](../../../tests/reconstrucao/verify_apk_owner.py) verificam origem única e invalidam a leitura anterior diante de alteração de insumos da campanha. O recibo `NOQ04nCR` tem duas aprovações.

Em e13ff5cc a remoção do impl de Process para ProcessIdentity em [registry.rs](../../../src/subsystems/android/lmkd/registry.rs) preservou `Registry<Admitted>` na produção e `Registry<Fake>` em testes. O tipo de produção era inferido pelo campo em lmkd/mod.rs 58. [R249-LMK7](../../../tests/reconstrucao/lmkd_state.py) passou a extrair o original sem recortar o impl nem reescrever o import de Usage. O gerador agora inclui o diagnóstico real. Após E0432 em `J1lAVJFg`, o recibo `IpVVwSFl` registra quatro aprovações incluindo R243-LMS1 a R243-LMS3.

## Grafo e13ff5cc

O GitNexus integral em e13ff5cc retornou as mesmas 102 triplas brutas e as mesmas 86 elegíveis de 1dcef85a, sem adição ou perda no recorte. A busca na fonte continua necessária para 19 pares. A migração posterior de UUID substitui uma relação de origem, sem acrescentar outro ponto de aplicação da regra.

O corpo de `uuid_text` introduzido em 0838045c só atendia dois métodos de [ashmem.rs](../../../src/subsystems/linux/ashmem.rs#L77). A inspeção de outros usos descartou `decode_boot`, que admite maiúsculas, exige NUL e rejeita zero, e `staged`, que recebe um trecho sem separadores. A revisão com todos os donos concluiu que o formato específico cabe em uma função privada do único módulo consumidor. A função chama [hex_text](../../../src/shared/algorithms/digest.rs#L101) para os cinco segmentos e preserva a comparação anterior de largura e separadores. A comparação dos corpos ignora somente a visibilidade e o novo import local. `device_path` continua aceitando uma quebra de linha final. `settings_array` ainda exige o tamanho esperado, a versão 4 e a variante admitida. [R241-LR5 e R241-LR6](../../../tests/reconstrucao/boot_identity.py) passaram em `KEHKpo5v` após o vermelho `NkeunmQx`. A relação de ashmem com `hex_text` fica separada até a atualização do grafo.

## Posições 356–370 da fila de Core

Confrontei as linhas físicas de `wave2/core.queue.tsv` com os registros atuais após conferir a integridade do objeto arquivado. As posições atuais da fonte abaixo incluem alterações anteriores de linha.

| Método | Evidência na fonte |
| --- | --- |
| [InstalledCode::app](../../../src/core/app/activity/visual_request/code.rs#L325) | Retorna o aplicativo admitido. Há usos em processes/direct.rs 41, 79, 119, 222 e 245 e em package_cache/recovery.rs 59, no estado de recuperação. O uso em app_worker.rs 467 pertence a teste. |
| installed 354 | Empresta o arquivo mantido pelo código instalado em `processes/direct.rs::start` 267. |
| admit_direct 391 | `start` 260 exige confirmação da testemunha entre conferências de alvo e inodes e revalida após o preparo. |
| [selector](../../../src/core/app/activity/visual_request/dispatch.rs#L7) | `authorize` confere geração, digest e modo antes de escolher o seletor. |
| read_dispatch 21 | A autorização lê exatamente 17 bytes antes de conferir o recibo. |
| check_dispatch 29 | `read_dispatch` exige geração e seletor correspondentes e um único vínculo do código. |
| check_storage 39 | `authorize` confronta geração, sequência, etiqueta, inode, número de vínculos e os dois inodes privados distintos. |
| supervise_finish 60 | `authorize` recebe primeiro A e mantém a identidade do processo nas etapas F e D. A perda L consome a geração depois do aceite. Uma mensagem incompleta permanece erro de protocolo. |
| [bind_packages](../../../src/core/app/activity/visual_request/mod.rs#L30) | A sessão só pode associar a entrega antes de materializar a decisão de cache. |
| cache_decision 37 | `authorize` e `package_cache/product.rs::decide` 32 consomem a entrega única sob identidade de volume conferida. |
| VisualRequest::acquire 99 | `session/adapter.rs::prepare` 276 solicita o plano para digest admitido, geração e modo. |
| [Lease::settings](../../../src/core/app/activity/volume.rs#L183) | `quickcore/binding.rs::prepare` 174 lê tabelas sob o volume. A ausência de config tem tratamento próprio. Arquivos transitórios, versões divergentes e troca do diretório impedem aceitar a leitura. |
| Lease::acquire 229 | Os caminhos de instalação, restauração, reserva e `visual_request/mod.rs::with_installed_code` 128 abrem o diretório antes do bloqueio. |
| existing 240 | `visual/mod.rs::reserved` usa a raiz existente sem autorizar criação. |
| lock_root 244 | Ambos os construtores exigem bloqueio exclusivo e vinculam a identidade da raiz e de data. Só o ramo de criação prepara anchor, objects e data. |

O recibo `UWlefVzh` registra 17 aprovações e 1.582 testes filtrados. Entre os controles estão a geração do plano, a perda de identidade de volume, os dados privados, a exigência de código autorizado e a ordem de encerramento. Encaminhei ao coordenador os consumidores complementares de `app`, `cache_decision` e `Lease::acquire`.

## Dependências de teste e dados de plataforma

No recibo `d1826e11`, as duas decisões pendentes de Shared descrevem **uma chamada direta** de [isolated_output](../../../src/shared/testing.rs#L29) a `platforms::process::sealed` e uma dependência transitiva por `isolated`. O [módulo de teste](../../../src/shared/mod.rs#L6) só existe sob `cfg(test)`. GitNexus retornou 33 chamadores de `isolated` (16 de Platforms, 17 de Subsystems), dois de `isolated_output` (o próprio `isolated` e o teste JIT `published_code_is_not_writable_outside_the_window`) e 13 de `eventually`, este último independente da abertura do processo.

O [teste de layers](../../../tools/architecture/layers.rs#L393) exclui expressamente um import de Platforms em Shared sob `cfg(test)`. A [política](../../../tools/architecture/policy.tsv) não descreve exceção geral de arquitetura. [inventory.py](../../../tools/architecture/inventory.py#L26) protege nominalmente o arquivo inteiro, liga o caminho ao SHA de base nas linhas 116–123 e confere o conteúdo no congelamento. Android confirmou que os pilotos Python não importam o caminho diretamente. O coordenador resolveu a pendência mantendo ambos os auxiliares no arquivo protegido de testes. Preservar o ambiente selado, a prova de exatamente um teste executado e o retorno independente de status e saída para JIT. Qualquer efeito fora de testes exige reavaliar a decisão. `eventually` permanece independente.

O catálogo `art-images.tsv` tem inclusão literal em `platforms/macos/thread_pointer/library.rs`. A outra ocorrência em `subsystems/android/runtime/profile.rs` é um comentário. [consumers.py](../../../tools/architecture/consumers.py#L174) distingue a inclusão literal e o contexto de teste. [layers.rs](../../../tools/architecture/layers.rs#L242) resolve caminhos Rust e imports, sem resolver o literal do catálogo como endereço de módulo. [requirements.py](../../../tools/architecture/requirements.py#L70) compara a tabela de pilares do Core. O coordenador aceitou a aresta específica de dados imutáveis. Reproduzi a contagem de 409 linhas de dados e o SHA-256 `7345eb6b12fbf81c5ae5218c33b04eaf64056a26498f4ce2bb5d2d08b8f906be` do [parecer de Platforms](interfaces_continuo.md). A aceitação não concede autorização geral de dependência de código.

## Posições 371–400 da fila de Core

Conferi a fila original pelo SHA do catálogo, as fontes e as chamadas. Linhas 371–385 já registradas no TSV durante a leitura. Na segunda metade, a leitura de código precedeu o registro de decisões.

- 371. `volume::inherit` passa ao filho uma duplicata do descritor e a identidade do volume. Chamadas em `session/adapter.rs:143` e nos testes de volume, inclusive o cenário de parâmetros incorretos.
- 372–373. Em `display`, `fmt` exibe a classe InvalidData e `source` expõe somente a causa de codificação. Preservar a diferença de diagnóstico da preferência.
- 374–378. `doctor::check` acrescenta a ressalva de assinatura e `inspect_file` delega a inspeção. Ambos passam por `apk_input::with_apk_bytes`, inclusive o callback `check_bytes` que projeta os achados. `check_bytes_with_digest` também atende `inspect_verified` e `split_profile` em admission_check. GitNexus confirmou os dois chamadores de produção e a chamada de teste do leitor.
- 379–382. Em `policy`, `fmt`, `source` e `from` preservam respectivamente mensagem de recusa, causa e classe PermissionDenied. `Declaration::read` separa ausência do arquivo de falha de leitura. Recibo `3EN8oAzx` com 13 aprovações e 1.586 filtrados em APK, display e policy. Não atribuir esses controles a todas as rotas de doctor.
- 383–386. `probe::class` e `fmt` distinguem rejeição de falha do executor. `probe` lê a marca do arquivo e `probe_apk` reutiliza o descritor e o prefixo em `with_open_apk`. Abertura de fluxo com tratamento próprio.
- 387–390. `profile::module` adapta o caminho de origem para o sítio. `arrive`, `settled` e `carry` conservam adoção da thread, trabalho medido e passagem opcional. Conferir o despacho por trait em `platforms/macos/stages.rs:394,317,379`, respectivamente.
- 391–393. `supervisor::run` recebe os argumentos da CLI em `interfaces/cli/call.rs:41`. `finish` respeita o saldo de captura e WouldBlock. `wait` drena os dois fluxos após o limite e cancela e recolhe o filho no prazo expirado.
- 394. `worker/admission::probe_impl` é comum às duas entradas em `worker/mod.rs:34,147`, com perfil, resolvedor e invocação próprios.
- 395–400. Em `worker/artifact.rs`, `open` delega a `open_with`, `open_all` distribui trabalho por índice e `open_unread` dispensa a leitura. `open_with` exige arquivo regular, tamanho e pins. `finish` compara versões no descritor e caminho, retira o modo não bloqueante e rebobina. `Input::read` mede quantidade e maior solicitação. Em `tests/differential/m03.rs` há nove chamadas de `open_with`, três de `open_all` e três de `open_unread`. Também há `open_all` em `tests/differential/bionic_resources.rs:112`. Essa inspeção não executou os diferenciais.

**Candidato de abertura.** Identifiquei dez aberturas somente de leitura por caminho com `O_NOFOLLOW | O_NONBLOCK` em Core e quatro em Subsystems, incluindo duas de verifier. O mecanismo de host cabe a Platforms. Manter no consumidor versão, vínculo, tipo, alteração posterior de flags e tradução de erro. Excluir aberturas com escrita ou append e travessia por descritor. Em `package_admission.py:136`, o piloto exige o import literal de private_files e extrai `digest_open_apk`, também lido por `container_source.py`. Conferir essas montagens antes de mover. Nenhuma implementação foi alterada nesta revisão.

**Conferência posterior.** Os quinze registros 386–400 foram incorporados. Conferi método, posição e consumidor. `k0SWUoJt` contém dois controles da ponte de perfil, oito de supervisor e cinco de artifact, 15/15. Os mesmos cinco de artifact passaram em `uvn8wZCJ`, que também registrou uma falha em `the_captured_transactions_are_rewritten_byte_for_byte` de Android, 665 aprovações e seis ignorados. A execução maior não pode ser contada como integralmente aprovada.

Em `65c845ba`, a nova [primitiva de Platforms](../../../src/platforms/macos/private_files/path.rs#L6) atende exatamente as 14 entradas de produção registradas, além de duas chamadas no mesmo teste de abertura do host. A montagem de [diagnostic.py](../../../tests/reconstrucao/diagnostic.py) havia falhado em `moxCkwO9` por dependências ausentes. Na primeira recuperação `CyQ3e16h`, a fachada de constantes ainda ocultava logs sob a feature keystore. Incluí diretamente os três módulos reais de constantes, o decodificador UTF-8 e o leitor de `path_reader()`. O recibo `8JDhaVNk` de `python3 -m unittest -v tests.reconstrucao.diagnostic` registra os três testes aprovados sem trocar as asserções.

## Posições 401–415 da fila de Core

Confrontei os quinze registros com a fila e os corpos vigentes. A consulta do GitNexus retornou 17 triplas de chamadas no recorte de arquivos. Completei na fonte as referências por reexportação e os caminhos de módulo.

- 401–405. `worker/entry::enter` recebe a preparação por `probe_impl`. A rota Linux publica a imagem na thread antes de entrar em Bionic. `probe_entry` é comum a `probe`, `measure_original_prefix` e `bootstrap_worker`. Cada entrada chamada por `process_entry::run` escolhe, respectivamente, Tls, Original ou LinuxWorker com seus parâmetros.
- 406–409. `launch_worker` é reexportado em `src/lib.rs:63`. `launch_worker_with_trace` recebe essa delegação e a de `tests/differential/m03.rs`, verifica o vetor de argumentos e passa a `probe_impl`. As duas chamadas a `bionic_worker_boundary` e `bionic_boundary` estão em `entry.rs:113,126`, com responsabilidades distintas de ponto de observação e diagnóstico de preparação.
- 410–411. `diagnostic_event::before_stop` mapeia nomes de serviço em `services::advance`. `fmt` publica o rótulo já tipado do evento.
- 412–413. `admission::fmt` combina causa e orientação na conversão de Denial. `decide` distingue instalação de execução e aplica restrições de assinatura, origem, container, modo e depuração. Encontrei chamadas via `policy` em `visual/launch.rs:83,185,251` e `visual/container/mod.rs:202`. O caso da tabela em `3EN8oAzx` passou.
- 414. A fonte anterior a `eb151384` vincula o original `diagnosis.rs#18:28#new` a `Check::new`, hoje linha 51. Chamam-no `doctor::check` nas linhas 19 e 24, `Finding::new` na linha 31 e `Finding::native_warning` na linha 40. O aviso nativo continua distinto do impedimento de admissão.
- 415. `Regime::parse` serve `interfaces/cli/launch.rs:272` e `profile/opening.rs:39`. As verificações de ida e volta e de caixa incorreta aparecem em `activity/regime.rs:164,166`.

## Grafo fa04705c

A revisão integral confirmada por `list_repos` devolveu 102 triplas distintas, 86 no recorte de [1dcef85a](#grafo-1dcef85a). A única troca em relação a e13ff5cc foi a origem de `uuid_text` em `hex_text`, de Foundation para `linux/ashmem.rs`, conforme `d8a802d0`. A discrepância temporária de UUID desapareceu. Restam 19 pares de fonte ausentes no grafo. São os cinco usos de `u64_at` em sockets e `lifecycle_array`, `manifest::take` para `hex_text` e os treze de `hex` descritos em [09d18492](#grafo-09d18492). A nova abertura de Platforms teve as 14 triplas de produção previstas. O teste do host foi conferido separadamente na fonte.

**Ampliação independente.** Consultei também `crc32`, `digest_hex`, `directory_offset_from_file` e os dois auxiliares de isolamento. As 51 triplas incluem 35 de isolamento, cinco de CRC (incluindo a fixture ZIP), uma do deslocamento e dez de `digest_hex`. As dez últimas têm correspondência na fonte. Há mais duas chamadas de `digest_hex` em [reference_capture.rs](../../../src/subsystems/android/binder/reference_capture.rs#L106), nas linhas 106 e 119, dentro de `writeln!` em `request` e `reply`. O módulo declara essas duas operações fora dos testes. O alias de teste `hex` é separado. `src/hosted.rs` usa função própria sobre a API pública e não chama o símbolo privado. O novo recorte acrescenta dois pares aos 19 anteriores, totalizando 21 lacunas de CALLS com fonte identificada.

## Posições 416–430 da fila de Core

- 416–417. Os rótulos de `Regime::name` têm usuários em `activity/regime.rs:99,164` e `interfaces/cli/bench.rs:44,77,751`. `uses_system_server` inclui SystemServer e Hybrid e orienta descrição, recuperação, reserva, sessão e escolha de aplicativo externo.
- 418–423. `preference` só aceita fallback para ausência e separa comprimento, codificação e valor. `engine` está no teste `tests/reconstrucao/configuracao.rs`. A entrada real é `display::read_preference`. `Declaration::read` delega via `Self::parse`. A declaração exige esquema e recusa campos imprevistos. `automation` e `tool` atendem `visual/launch.rs:165,218`. `texts` aplica a validação de cada item e `digests` fornece a referência de `hex` pelo reexport de Foundation, uma das lacunas de callback do grafo.
- 424–426. O histórico `9e3d4ba2` liga `still_running` a `Running::try_wait`, que repete interrupção e preserva status e erro. Só a observação de filho vivo permite a tentativa de cancelamento por `cancel_and_wait` e a limpeza por `Drop`. `supervisor::wait` trata prazo e erro de observação. Conferi também `binder_domain/services::request`, `artd::retire`, `installer::{preflight,send}`, `direct::start_allocator` e o braço Std de `Spawned::try_wait`. Em `processes/managed.rs:53,64` o campo interno é Child diretamente. Não atribuir a chamada ao invólucro.
- 427. `Totals::default` inicia o tempo exclusivo em `Some(0)` e atende `accumulate` por `groups.sites.entry(...).or_default()`. `complete` compara `Loss::default`, de outro tipo. Encaminhei a distinção ao coordenador.
- 428–430. `adopt` associa a nova thread à sessão e conserva o pai. `settled` distingue retorno sem classificação, sucesso e erro. `handoff` exige sessão de propriedade do produtor. Consumidores em `app/profile.rs` por `Passage::arrive` e `Observer::{settled,carry}`.

## Propriedades e verificação de armazenamento

Em `android/properties`, conferi os chamadores de `read_info` e a preservação do tempo de vida do descritor. `PropertyReader::open` transfere a propriedade e `SessionAreas::open` empresta `&mut file`. O limite da leitura continua em PROPERTY_INFO_LIMIT. `jCS9NDKD` registrou dois testes aprovados. `Publisher::update` publica o serial global antes dos dois despertares. A segunda chamada ainda ocorre quando a primeira devolve erro. Esse contrato impede substituir o trecho completo por `notify_global`.

Em `android/package/signature`, comparei a fonte com `e14fcdaa`. A retirada afeta apenas `verify_for_storage` e seu nome na fachada. A montagem exige as duas guardas de keystore das funções com digest, a da fachada, a ausência do nome antigo e as chamadas em `approval.rs`, `launch.rs` e `staging.rs`. A referência do Java permanece intacta. `ik1jXOng` falhou em test_signature e test_paths e `G8nKgXs5` passou nos dois. A prova cobre a estrutura e os controles da montagem.

## Posições 431–455 e 217 da fila de Core

Conferi a posição de cada método sobrevivente no TSV e a fonte anterior ao desaparecimento de `deferred`. O recibo `S9U3tdWd` reúne nove testes de container, cinco de transação e seis de admission_check, todos aprovados, 1.580 filtrados.

- 431–433. `container::invalid` cria o diagnóstico de manifesto ou conteúdo inválido em `location.rs`. `random` obtém 16 bytes de entropia do host para publicação, preparo, remoção e recuperação, inclusive em `neighbors/code.rs:89`, `pending.rs:262` e `environment.rs:222`. `recover` relata falha de limpeza da transação em `administration::reset`, `removal::remove` e `publication::validate_publication`.
- 434–436. `install_source` lê a origem registrada e `launcher_name` admite somente um nome de launcher válido a partir do diretório conferido. `installed_signers` preserva a linhagem usada por `write_update`, `existing_for_preview` e `silent_update_from_store`.
- 437–439. `install_confirmed` cria as opções com confirmação. `install_with_options` lê o recebido e passa a `install_received`, também chamado por `approval::silent_update_from_store`.
- 440–446. `preflight` classifica falhas de leitura antes de `preflight_bytes`. `preflight_bytes_with_digest` e a rota sem digest convergem em `preflight_input`. `verified_profile` e `verified_profile_with_digest` acomodam a inspeção já verificada. `opening_profile` atende a abertura autenticada, e `split_profile` atende autenticação, inventário instalado e substituição do código.
- 447–450. `install_profile` recusa incompatibilidades antes de `install_rules`. A regra distingue assinatura única ao chamar `reserved_install_package_for`. A consulta sem identidade por `reserved_install_package` atende `pending_package`.
- 451–455. Em `eb151384^`, `deferred` dependia do texto da evidência de ELF. `blocking` passou a selecionar a variante Blocking em `inspect_verified` e `split_profile`. `report` combina inventário, registro e incompatibilidades. `static_profile` valida o perfil e usa `sdk_level` com primeiro dígito não nulo e conversão para u16.
- 217. `base_without_library_config` valida a forma da linha antes de aplicar `config_path` ao caminho e ao destino de alias. Caminho relativo, componente vazio, ponto, pai e `etc/{permissions,sysconfig}` são recusados. A função local em `system_profile/libraries.rs:13` não tem equivalente de mesmo contrato em Shared ou Subsystems.

Na revisão suplementar, `application_directories`, `managed_pair` e `managed_entry` conservam o proprietário obtido do diretório inicial e o percurso por componentes. `inspection_size` atende as três rotas de inspeção. `preview_profile` é usado pela prévia e `inspect_verified` pelas duas origens de inspeção verificada. O recibo `eGRlG3Gz` registra 12 aprovações.

## Posições 2–20 da fila de Core

Para as origens em `app_snapshot`, `app_worker` e `binder_policy`, comparei a fila por SHA, o TSV, o grafo fa04705c e as fontes. `eGWvK1wr` teve 23 aprovações, 1.577 filtrados e um ignorado, `a_confined_worker_reaches_only_its_part_of_the_shared_storage`. Esse teste de contenção não foi validado neste recorte.

- 2–5. `descend` percorre o prefixo do caminho absoluto e cria diretórios quando solicitado. `relative` entrega o pai e o nome aos métodos locais e também a `package_cache/product.rs` em `bind:80` e `check:122,125`. `source` exige arquivo regular. É usado por role_apex, set_time_zone, checked_package_path e cache de pacote. `project` verifica a cópia de destino. O homônimo de app_worker usa outro contrato. O `descend` de [Linux](../../../src/subsystems/linux/descriptors/volume/opening.rs#L76) entra em um diretório por componente e traduz erros para o convidado. Ambos delegam a abertura a Platforms.
- 6–8. `jars` valida unicidade e campos do manifesto. A escrita hexadecimal aceita maiúsculas, o que impede substituir o teste de formato por `shared::algorithms::digest::hex`. `Projection::freeze` fixa a seleção e `check` compara ordem, multiplicidade e bytes completos.
- 9–11. `native_pin` exige uma única entrada. `create` é chamado por `visual_request/dispatch::authorize` e `processes/direct::start`. `add_trusted_roots` materializa no snapshot as raízes preparadas pelo contrato Android.
- 12. `wait_for_activity` usa `expect_control_byte` e o marcador RUN_ACTIVITY. Controles locais incluem EOF e byte incorreto.
- 13–17. `stop` delega a `stop_reporting`. `reported_code` preserva saída normal e sinal negativo. O relatório precede as verificações de envio e sinal esperado. `finish` aguarda check-policy em `binder_policy::supervise`, `volume::initial_data` e `direct/participants::supervise`. `wait_success` passou para `core/app/supervisor.rs` em `649a7b6c`.
- 18–20. `policy_command` prepara o comando selado e os argumentos do avaliador. `direct` e `installation` selecionam os dois destinos de log por `logged_policy`, acionados por participantes e volume, respectivamente.

## Posições 21–40 e registro do instalador

Conferi as posições e colunas das vinte funções no TSV, incluindo a transferência de proprietário de `empty_area`. O grafo fa04705c precede essa transferência. As posições seguintes usam a fonte publicada.

- 21–24. `logged_policy` escolhe o log conforme a fase. `start_policy` cria o par de canais e entrega a ponta ao filho. `Evaluator::prepare` associa a decisão à fase em `session/mod.rs:139`. A chamada de `supervise` em `session/collection.rs:37` verifica o byte antes de iniciar o processo. O recibo anterior de supervisor não substitui a execução de uma sessão completa.
- 25–28. `create` recebe o diretório e o componente de destino via `relative`. `build_properties` prepara os insumos e `properties` incorpora áreas mutáveis. Em `9496d373`, `empty_area` passou a [Android](../../../src/subsystems/android/properties/mod.rs#L59). Reconstruí a referência com os valores 112, 0, 0x504f5250 e 0xfc6ed0ab em u32 little-endian completados por zeros até 131.072 bytes. O SHA-256 coincide com o de `zero_area`, cujo corpo é idêntico ao anterior. O tamanho inicial vem de NODE_SIZE 20 e VALUE_CAPACITY 92. O teste R241-AREA1 confere cabeçalho literal e zeros sem depender dessas constantes. `yAFuyTjs` registra sete aprovações. `st7u66rI` registra 55 aprovações e 1.546 filtrados.
- 29–33. `compose` forma o manifesto a partir de XML. `mounts` verifica a declaração de montagens e a geometria antes de `publish_inventory`. `data_system` cria o diretório em data e `data_geometry` verifica a captura antes de registrar a geometria. O caminho direto e o gerenciado compartilham essas operações.
- 34–38. `install_properties` atende `visual/provision::with_product` e o controle `package_tables_match_snapshot`. `direct` é chamado por `binder_domain/direct/mod.rs:195`. `boot_id` prepara a identidade com entropia do host, fixa os bits de versão e variante e escreve o registro. A validação lexical de ashmem não gera identificadores. `managed_framework` alimenta `stage`, chamado em `session/mod.rs:131`.
- 39–40. `run` e `preview` delegam a execução com parâmetros de instalação e visualização diferentes. A reexportação em activity é usada por `interfaces/cli/mod.rs:289,291`. `launch_client` também chama `run`.

O contrato [registration](../../../src/core/contracts/install_receipt.rs#L5) constrói ICE1 seguido de dispositivo e inode em 20 bytes ao todo. GitNexus confirmou os dois usuários, `register` no Core e `serve_with_receipt` em Android installd. A operação distinta `receipt` tem três usuários na fonte. O grafo mostra `create` e `verify`, e a leitura de `installd/endpoint.rs:32` confirma também `event_source`. O registro não lê pacote nem decide o prazo do canal. O recibo `oNkPjWpf` teve quatro aprovações. Nenhum equivalente em Shared.

## Reconciliação 20cf5cb2

Repeti as consultas do GitNexus em 20cf5cb2. As 102 triplas do recorte de palavras e hexadecimal e as 51 da consulta ampliada coincidem com fa04705c. Há **21 pares ausentes de CALLS**. Conferi em cada origem o import, o corpo que usa a função e o controle correspondente. Após a conferência e os quatro controles adicionais, **zero consumidores desses 21 permanecem sem classificação**. Não atribuo à indexação a cobertura obtida nas fontes.

| Destino | Usuário ausente de CALLS | Prova e limites |
|---|---|---|
| digest_hex | reference_capture::request, reply | As chamadas dentro de writeln! recebem os bytes originais. R249-CAP2 e R245-RCLG1–3 em `NrMK9QLE`, nove casos aprovados no conjunto, inclusive falhas do destino. |
| u64_at | inet/options::set_option | O piloto R241-LI3 extrai o setter, usa o alias real e exercita SO_RCVTIMEO de 16 bytes. `3dVBjUkV` teve dez aprovações. |
| u64_at | inet/messages::message_of | R241-LI4 no mesmo recibo passa cabeçalhos e vetores à rotina extraída com o mesmo leitor. |
| u64_at | packets::message | R241-SHLINK2 executa as cinco expressões extraídas, com deslocamentos 0, 32, 40, 24 e 16 em cabeçalho desalinhado, comparadas com inteiros independentes do Python. Não executa o transporte. |
| u64_at | rights::decode | R241-SHLINK3 usa o decodificador completo e o alias importado de sockets. Inclui controle curto, controle com e sem padding e comprimento com byte mais significativo alterado. O piloto anterior de padding tinha um leitor local. |
| u64_at | elf/dynamic::lifecycle_array | R241-SHLINK4 extrai a guarda matches! aplicada ao bloco de oito bytes sem relocação. Zero e todos os bits ligados são sentinelas. Uma diferença em qualquer byte impede ignorar o bloco. As demais operações do carregador ficam fora da prova. |
| hex_text | environment/manifest::take | R247-MAN2 exerce identificação de 32 bytes na leitura de detalhes. |
| hex | environment/manifest::parse, splits, take | R247-MAN2 lê digest principal, splits e listas de signatários e linhagem usando o callback de lista. Em `In4jAbbA` passaram dez dos onze casos, inclusive os três de manifest_cost. O erro foi de zygote_dispatch e a repetição `4Dj5vRXb` passou em quatro casos. |
| hex | admission::bind_session, admission/registry::row | R247-ADM3 em `4Dj5vRXb` recompõe as entradas e os limites de identidade por registro e vínculo de sessão. |
| hex | configuration::digests | O callback de texts é exercitado pela declaração de política em `3EN8oAzx`, incluindo signatários e chaves. |
| hex | package/contents::examined | A negativa `examined("not a digest")` pertence ao caso de veredicto privado de `JGptjqdu`. |
| hex | package/contents::remember | R241-SHLINK1 usa o corpo real com o predicado de Shared e cache instrumentado. A largura errada, letra maiúscula ou fora do alfabeto impede contato com o cache. O texto válido chega uma vez ao escritor. |
| hex | signature/cache::read_cached, write_cached | `signature_cache_roundtrips_and_skips_verifier` e `signature_cache_never_promotes_storage_v1_to_verified` em `JGptjqdu`. |
| hex | verifier::verify_file_with_digest, verify_snapshot_cached, parse_verified | A ida e volta usa as duas primeiras e inclui recusa de digest inválido. As provas de resposta válida e malformada passam pela terceira. `JGptjqdu` registrou 666 aprovações e seis ignorados, com os casos citados aprovados individualmente. |

Os quatro novos controles em [shared_links.py](../../../tests/reconstrucao/shared_links.py) passaram no recibo `0PCG83l6` em 2,985 s. Comando `python3 -m unittest -v tests.reconstrucao.shared_links` pelo coletor. Não houve mudança de produção.

## Binder em Core

Conferi 93 origens de `binder_domain_fase.tsv` e o registro incorporado a `fase_core.tsv`. Os 91 sobreviventes estão nos caminhos e colunas indicados. `d5d4f8f4` retirou a delegação de `user_directory`, agora chamada em user_settings. `8bbc8d22` substituiu `profile_path` pelos acessores de PROFILE_PATHS. A consulta retornou as mesmas 214 triplas em fa04705c e 20cf5cb2. Para 32 dos 91 sobreviventes a busca por caminho e nome não mostrou chamada direta. Conferi os pontos descritos nos registros, inclusive a destruição implícita de Broker, as closures de supervisão, a coleta em `direct/mod.rs:163` e a retransmissão em `presenter/window.rs`.

Os 25 nomes de controles nativos e R248-USER1 aparecem aprovados em `1lr24pla` (45 aprovações, dois ignorados). Para os seletores, conferi os argumentos registrados e os resultados. BDM e CS em `3moboANN`, ACH em `FwevuEyf` e `Um8HDphE`, WCM e CDN em `8ye6sXYO` e `9KaKyfQC`, APV1 e APV2 em `LmNrKMLZ` e `RrUniu57`. A guarda de diretório e a configuração de concessões passaram em `0NCSCWnu` e `H7LIu5e8`. Para as aberturas, o seletor efetivo em `1R5AVDvD` é `path_open.PathOpen.test_routes`. A colisão com collector_paths foi resolvida com R241-PATHOPEN1. R241-CMP1 passou no conjunto `uOqISBBa`, com dois erros em outros pilotos corrigidos em `4F29n9Cz`. O recibo `XPSLnL1z` corresponde a R249-BC1 e BDM4.

Na recuperação de R248-OCL1–6, `qEXpObu2` apontou ausência de open_component e sha256_hex e a assinatura anterior de admitted. [stop_identity.py](../../../tests/reconstrucao/stop_identity.py) agora inclui as funções reais de abertura e de propriedade do diretório. O caminho de admissão de APK é uma sentinela que deve falhar se alcançada. Os seis casos originais permaneceram idênticos. `hsMS6GZF` teve seis aprovações, incluindo as recusas PermissionDenied esperadas.

## APX7 e FRT5

Reproduzi os 41 corpos de APX7 em `67ed4478` com SHA-256 `ade348189bb59be4f448d4eb58a507932ef97ae7089864ad320339e51291b09d`. Em `f0e03091` a cauda preserva o prefixo de hash `48d93e1d14`. Reaplicando apenas as inversões históricas dos literais, leitura de pins e estado instalado, todos os 41 coincidem por unidade, nome, ocorrência e corpo. `678366da` acrescentou `blob_parts` e `stored_blob`. Com os dois, o agregado normalizado tem 43 corpos e SHA-256 `d8c0bd4e32b57f34e7bd49ea7eb84650a1afed47e8e2c0ffa195607843a50efd`. Mantive o piloto intacto na revisão.

No recorte FRT5 anterior à troca de APPLICATION_UIDS, a comparação com `67ed4478` encontrou 16 corpos. As únicas mudanças em `own_user_only` e `placed` substituíram valores idênticos de INTERACT_ACROSS_USERS e SYSTEM_DATA_DIR. A cauda passou de `7d3c57fb` para `17c7b6a7` pela centralização dos auxiliares de captura e TYPE_HANDLE. As nove referências a Core pertenciam a constantes Android.

## Posições 41–100 da fila de Core

Conferi os 60 locais de método por caminho, linha e coluna, incluindo os homônimos de workspace e os dois construtores de product. A leitura de chamadas complementou closures, passagens de função, reexportações e pontos de entrada em outros crates. A revisão não executou a suíte diferencial.

- 41–43. `window` limita a duração antes de delegar. `confine_worker` chega como callback em `tests/differential/m03.rs:4872`. `launch_client` é chamado em `hosted.rs:136`. A reexportação em activity preserva as três entradas.
- 44–46. `broker_trace.rs` é incluído por atributo path em `session_broker.rs:11`. O auxiliar `delivery` constrói Delivery e `session_broker` chama `report`. A falha de relógio, conversão ou emissão sinaliza perda. `emit` compartilha a escrita de registros completos de gate_trace.
- 47–52. `catalog::admit` atende `Entry::inspect`, `report` e `package_cache/code::check_code`. `visual_profile` e `admit` compartilham `check_visual`. `same_record` separa quatro campos em `fields` e preserva o sufixo integral. A diferença tolerada é a numeração do dispositivo após remontagem. `names` atende a seleção em `visual/selection.rs:139`.
- 53–57. `pins` fornece signatário e componente a `bind`, `launch_client`, `identity` e `pinned`. `identity` também atende `binder_domain/managed.rs:141`. `pinned` monta a entrada, `inspect` confere o APK e `record_for` compõe o registro usado por `record` e `resolve_record`.
- 58–64. `resolve` delega a `resolve_with_digest`, também usada na reserva. `recorded` consulta o estado para profile_next. Ambas as rotas chegam a `resolve_record`, que confronta proprietário, identidade do volume e digest. `preparation` e `installation` enviam o quadro via `send`, também chamado por `session/adapter::authorize`. Abertura por caminho da instalação e conferência de pins continuam separadas.
- 65–68. `destination` abre o destino de acréscimo. `emit` codifica observações de saúde e `append` recusa escrita curta. `traced_health` vem do adaptador em `hosted.rs:121`. O rastro do broker também conserva o limite de uma escrita por linha.
- 69–74. `valid_name` aceita até 40 bytes. A gramática de visual/environment admite até 64 e tem regra própria de primeira posição. As de verity e app_info tratam outros formatos. `expect_control_byte` atende o trabalhador e a conexão da janela. `identity` lê 16 bytes. `admit` e `verify_owner` protegem a sessão e o diretório aberto. Há verificações em revisit, settings_snapshot, nas operações de visual_request, nas decisões do cache e no fluxo pendente. `visual_environment` é usado em `session/adapter::execute`.
- 75–81. `prepare_art_descriptors` parte de `hosted.rs:217`. `session_path` obtém uma geração e delega a `session_destination`. `essentials` provê a raiz e `laboratory` o diretório de aplicativos. `workspace` tem duas definições mutuamente exclusivas pela feature bundled-runtime. Uma usa sessões visuais e a outra resolve target/differential.
- 82–84. `execute` recebe a decisão de lançamento das entradas de bootstrap. `uptime_ns` usa UptimeRaw e é passado como função na sessão do broker. Também atende reuse, gate_trace, spawn_observed, child_sample, reserva e lançamento visual. `counter_request` limita a modalidade do ensaio de Counter no comando do apresentador.
- 85–88. `check_version` preserva diagnóstico da mudança. `same_identity` compara GID e admite a mudança isolada de ctime sob reconferência de conteúdo em `check_manifest` e `Setup::decide`. A função `same_version` da plataforma compara ctime e usa outra lista de atributos. `read_limited` rebobina, lê até o limite mais um e exige quebra de linha. Atende `check_manifest` e `Pending::bind`. A função homônima de execution abre por caminho e passa o tamanho como estimativa.
- 89–94. `cache_dir` em `cbbe24c5` aplica `is_private_directory` ao metadado de cada diretório aberto. A recusa conserva PermissionDenied. `prepare` chama `optional(cache_dir(...))`. `matches` atende publicação e recuperação. `unchanged` reconfere a entrada nomeada. `apk` é usado em bind e framework_status. `session` também é chamada em check e publish. `optional` só aceita ausência.
- 95–100. `open_store` atende `verified_store` e `recovery::framework_status`. O caminho verificado sustenta a leitura dos registros de instalação. `from` preserva a identidade da aplicação. O construtor de Setup recebe o volume e a aplicação, `decide` confere o proprietário e a versão e o outro construtor em product recebe os logs, bytes e arquivo original.

## Diretórios, sessões e fila de Core 101–125

Em 76d5b4c2, o Context Mode confirmou as posições dos 27 destinos de Core e dos 22 de `activity_extras_fase.tsv` e `activity_additional_fase.tsv`. O GitNexus retornou 375 triplas distintas nos arquivos, das quais 129 correspondem a estes destinos por caminho e nome. A relação nominal sozinha admite homônimos e omite callbacks.

- A abertura de diretórios sem seguir o último elo cabe a Platforms. `snapshot::open_session_at` abre o filho do descritor do pai em `open_session`, `snapshot::create`, `app_snapshot::create` e `role_apex::stage`. Não reabre o pai previamente fixado.
- 101–105. `bind` e `check` vinculam o manifesto e os arquivos à sessão. `prepare` recebe a decisão de cache, `publish_decision` distingue recuperação de publicação normal e `publish` reconfere a versão. A aparente recursão de `publish` no grafo é `private_files::publish`. O teste em `package_cache/mod.rs:540` chama a decisão.
- 106–115. `package_records` serve a atualização e a reconciliação. `commit_update` substitui réplicas após validar a identidade. `publish_checked` e `check_pending_state` convergem em `verify_stopped_installation`. `read_installed_state` serve à conferência pendente, ao aplicativo admitido e à consulta de outro pacote. `installed_state` é chamado em `visual/recovery.rs:90` e `quickcore/binding.rs:337`. São testes os usos de `app_worker.rs:489`, `system_profile/mod.rs:448`, `visual/mod.rs:257` e `package_cache/mod.rs:595`. `component_used` delega a `commit_component_use`, também exercitado na linha 593.
- 116–121. `framework_status` consulta a necessidade de recuperar e o estado autenticado. Em `package_list`, `denied` preserva o erro e `check` delega a `check_build`, também usado por `publish_checked`. A verificação da sessão tem chamada produtiva em `session/collection.rs:95`.
- 122–125. `ReservedLaunch::start` instala `companions.start(sequence)` em `processes/direct.rs:337`. Ambas as concessões atendem também `initial::spawn_observed` nas linhas 173 e 176. O construtor de `DirectLaunch` é usado em `quickcore/binding.rs:277` e nas provas de `app_worker.rs:278,303`. O grafo liga `start` a `new` por engano, pois o trecho constrói `Vec` e `Box`.

Os 22 destinos adicionais mantêm a seleção de JAR, o ambiente de confinamento, as propriedades, o particionamento do Store, as concessões e a composição APEX junto aos respectivos consumidores. Em `user_settings`, a leitura por descritor e a nova conferência do diretório preservam o vínculo ao volume. `system` e `secure` chegam a `grants.rs:293,295`. A sondagem em `volume.rs:164,187` inclui o fechamento local de leitura. Em QuickCore, `collect_image` reúne a tarefa auxiliar mesmo com falha do manifesto. `read_defaults` é passado como função a `link.run` e `unwrap_or_else`. O instantâneo do APK, a confirmação dos inodes e os três adaptadores de entrada mantêm os limites, a versão e a decisão de admissão locais. `diagnostic_digest` chega ao adaptador de sessão na linha 22.

Em `activity_services_fase.tsv`, os 12 destinos conferem na fonte. Entre as 13 triplas do grafo, `observe → new` instancia o construtor de thread e `drop → drop` chama a função livre. `ObservedChild::new` aparece em `session/collection.rs:32`, seguido de três observações e da coleta na linha 74. A destruição libera o filho antes de reunir os observadores e `join_all` mantém o primeiro erro sem pular os demais. `collect_scoped` serve às três supervisões Binder. Em `wait_exit`, os quatro consumidores produtivos fazem cinco chamadas com prazos próprios. Os testes de supervisor cobrem prazo e seleção de status. A configuração é analisada pelo `LazyLock` de `activity/mod.rs:25`, com quatro usos de framework, dois de arquivo e dois de janela sobre o mesmo resolvedor.

Os pilotos focais de diretório tiveram 25 êxitos em 28 casos em `wk7nmOLq`. O recibo `emLAS13g` acrescentou PI3 e ST2, ainda com dois erros de montagem. `9f3BsZMG` confirmou SR1–3, VET4, RET1–2 e DIAG1–3 com os extratores corrigidos. R248-WCM4 falhou em `f37qYxdE` pela referência antiga e passou em `vxJmfOfz` exigindo o novo dono e a ausência do padrão anterior. São 37 casos distintos. Esses resultados não validam os demais destinos por associação.

## Chamadas indiretas no Core e Binder

Em 76d5b4c2, a fila de Core 126–155 recebeu 37 associações nominais do GitNexus. `DirectLaunch::reserve` chama `WindowReservation::reserve`, sem recursão. Em `binder_domain/direct/mod.rs`, `run` faz a reserva na linha 76, abre a atividade na 125, inicia o atendimento na 143 e solicita o serviço de nomes na 181. `initial.rs:179` exige o processo vivo depois de iniciá-lo. Os caminhos de rede de `direct.rs:280` e `initial.rs:172` decidem respectivamente a disponibilização de raízes confiáveis e a concessão do canal. O primeiro não substitui o segundo.

Na fila 156–195, as 41 associações nominais foram confrontadas com as fontes. `SharedStorage::opener` é passado a `map` em `quickcore/binding.rs:282`. O comando é montado para a atividade inicial, os processos auxiliares e o gerenciado. A montagem do APEX tem chamadas em `session/mod.rs:129` e `binder_domain/direct/mod.rs:193`. `Payload::tree` aparece nas visitas de documentos e APKs. A função de teste `entries` é distinta de `files::entries` em `append_entries`. Os consumidores de assets incluem o adaptador de sessão e o comando do apresentador. A sessão é criada por execução, provisionamento e reserva visual.

Os 20 destinos de `core_relations_fase.tsv` conferem com a fonte. Das 49 associações nominais, as referências de teste a `LaunchSlot` não bastam para localizar `Grant` e `Decisions`. A fonte liga `bind` e `take` a esses tipos em `install_receipt.rs` e `visual_request/mod.rs`. O mapeamento de `Finding::into_check` e a produção dos campos de saúde e suspensão chegam por callbacks e chamadas encadeadas. Nos 32 destinos de `display_graphics_fase.tsv` há 62 associações nominais. A CLI usa a fachada de display para escrever o zoom e interpretar forma e motor. `apply_pressure` passa o predicado a `suspend_idle`, e o compositor lê o prazo por nível de pressão.

No Binder, os pares de funções homônimas foram separados por arquivo e linha inicial de cada alvo. As 53 triplas de GitNexus dos cinco alvos de `android/binder/wire.rs` têm usos no intervalo do chamador, incluindo closures. O confronto de fontes com Subsystems isolou 84 usos de `Reader::handle`, 46 de `nullable_local_binder`, 13 de `binder`, 175 de `Reader::interface` e 61 de `Writer::null_binder`. Respectivamente 5, 1, 2, 19 e 36 desses usos caem nos intervalos identificados pelo grafo. O levantamento separou os métodos de escrita pelos argumentos, receptores e tratamento do retorno. Em particular, `facades/tests.rs:1742` e `display/display_manager/callbacks.rs:41` constroem mensagens com Writer. As contagens são de fonte, sem inferência de frequência de execução.

## Entradas de perfil e registros opcionais

O movimento para `activity/profile_inputs.rs` agrupou os identificadores de sistema e produto, a referência ao mesmo arquivo de pins e os caminhos das imagens e do Store. `package_cache/product.rs` já consultava `system_profile::verify`. O módulo irmão evita que a resolução física das entradas precise da implementação de cache de pacotes. A leitura do inventário conserva o identificador da edição. Em `system_split.py`, o teste R246-SP1 recusou a nova referência a PINS em `zrj8sp3S`. A comparação da seção protegida com 76d5b4c2 encontrou uma única expressão alterada. A montagem exige a nova expressão uma única vez e restitui o nome anterior só para validar o hash original. O recibo `6wEo5qCS` confirmou SP1, SP4, CODEC1, P3 e AP3.

Em a8232dc5, `parse_digest_hex` tem três pares produtivos no GitNexus, conferidos pelo Context Mode. Em `activity/bootstrap.rs:61` o cliente converte o identificador do signatário. Em `visual/neighbors/discovery.rs:48,75`, `Shared::app` recebe o digest calculado no caminho de arquivo ou de mapeamento. Na linha 175, `declared_by` confere a base admitida. A origem histórica `hex_to_32` foi removida em 38a23f56. Sua leitura de pares por `from_str_radix` aceitava um sinal positivo, enquanto o leitor de Shared exige dois dígitos. As rotas em questão recebem a representação hexadecimal gerada na leitura da base. O controle local `exact_hex_digest_round_trip` inclui mistura de maiúsculas e minúsculas e erros de formato.

O diff de 26c1596c preserva os seis limites de leitura de `read_optional_record`. Em componentes e documentos, a ausência continua representada por vetor vazio. Idiomas e tamanho da janela devolvem ausência, o recibo de origem mantém o limite de 160 bytes e a listagem pendente passa à próxima instalação. Só `NotFound` vira ausência. O registro vazio continua entregue ao leitor do respectivo domínio. R241-OPTREC1 verifica o contrato com um dublê de leitura e procura o uso da função nos seis arquivos. A inspeção individual dos chamadores foi feita na fonte.

Em `visual/container/location.rs`, `base` descarta o digest e tem três consumidores de teste no módulo pai. A análise upstream do GitNexus não detectou essas chamadas sem qualificação. O import privado e a implementação passaram a exigir `cfg(test)`. O controle R241-CBASE1 verifica os três usos e o encaminhamento dos bytes e do erro com um dublê de `base_with_digest`. O recibo `YZtCsrsR` precedeu o ajuste e `IJKsdiGi` confirmou CBASE1, CO1, CO3 e AR1.

O exame das 23 decisões de `visual_request` confirmou os 22 destinos e a mudança de `direct_roots` para testes em 8942f071. A versão dos arquivos passa a ser conferida por chamada direta a Platforms. As aquisições de `VerifiedPackage` e `InstalledCode` são distintas. O controle de atualização de `VerifiedPackage` é chamado por `verify_pending_app` na confirmação intermediária e na final. A verificação de despacho ocorre antes da entrega ao processo do instalador, à atividade e ao canal gerenciado.

## Continuidade

Em uma leitura de posições locais foram confrontados 468 registros de Subsystems, 164 de Interfaces e 170 de Platforms. Cada posição apontava para o nome indicado no arquivo e coluna registrados. É uma conferência de localização. A revisão semântica desta unidade limita-se às decisões descritas acima. Cada fila evolui separadamente. Conferir a revisão e o recibo incremental antes de resolver os impedimentos ou aceitar novas migrações.
