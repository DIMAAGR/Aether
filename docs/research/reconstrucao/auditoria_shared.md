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

Conferi separadamente os dois arquivos protegidos de isolamento. `src/shared/testing.rs` e `tests/common/mod.rs` conservam os hashes de [base.tsv](base.tsv). O teste de integração recebe nome completo e usa Command::new. O unitário deriva o nome do módulo e delega ao comando selado. A diferença de ambiente de lançamento impede substituir o unitário pelo análogo de integração sem nova prova. A [pendência 157–158](shared_continuo.md#isolamento) continua aberta.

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

[hex_text e hex](../../../src/shared/algorithms/digest.rs#L101) surgiram em Foundation em f4b92f86 depois da fila original. A comparação dos dois corpos com a versão anterior à transferência confirmou igualdade textual. Há uma criação suplementar por destino em Shared. As três origens históricas continuam nos respectivos registros de consolidação de Core e Subsystems. [phases.py](../../../tools/architecture/phases.py#L97) permite uma criação com múltiplas consolidações e exclui criações da contagem de decisões históricas.

**Fronteira.** A [política](../../../tools/architecture/policy.tsv) permite a Foundation e ao Android importar Shared. A reexportação Android anterior importava Foundation fora dessa lista. As duas fachadas preservam os nomes. Manter UUID na Foundation conserva a gramática de segmentos. No próprio Shared, `parse_digest_hex` aceita maiúsculas, converte para bytes e depende de configuração de compilação. Sua interface e o processamento de assinaturas permanecem inalterados. Os três donos e o coordenador concordaram com a separação. Platforms confirmou que nonce e UUID do host permitem maiúsculas.

**Alcance.** Em 649fecb6 o impacto GitNexus até três níveis foi baixo para cada predicado. Para `hex_text` retornou dois consumidores diretos e 15 atingidos. Para `hex`, três diretos e dez atingidos, com oito chamadas descartadas na indexação. O resultado combinado de `detect_changes` abrangeu 26 arquivos e um fluxo de Binder. A verificação dos alvos novos depende do grafo atualizado. A leitura das importações e chamadas encontrou os seguintes pares efetivos.

- `hex_text` recebe chamadas de `hex`, `uuid_text` e [manifest::take](../../../src/subsystems/environment/manifest.rs#L332), este com largura 32.
- `hex` atende três métodos de identidade em Core, dois de admissão Android, dois de manifesto por chamada direta e sete pelo [alias hex_digest](../../../src/subsystems/android/package/signature/mod.rs#L26). Dois outros métodos passam a função como argumento. [configuration::digests](../../../src/core/services/configuration.rs#L131) entrega o predicado a `texts` para signatários e chaves de ferramentas. [manifest::take](../../../src/subsystems/environment/manifest.rs#L349) entrega o predicado a `list` para a linhagem e os signatários. Há 16 consumidores lógicos, incluindo `parse_verified` uma única vez apesar das três chamadas.

**Prova.** [R241-HEX1](../../../tests/reconstrucao/shared_hex.py) extrai os dois corpos reais sem carregar dependências do algoritmo de digest. Vermelho `212502.YBCUgwrx` por ausência de `hex_text` no destino, verde `212637.mDpLgoUn` com um teste aprovado. O piloto confere limites de largura, vazio, letras maiúsculas, sinais, espaço, quebra de linha, byte nulo e caracteres não ASCII de mesmo comprimento total em bytes. Dez pilotos de Foundation dependiam de extração ou inclusão do módulo anterior, distribuídos entre os responsáveis de Core e Subsystems.

Os predicados e suas reexportações foram publicados em f272f208. A localização foi conferida em 101 e 109 de digest.rs. A reconciliação de consumidores permanece aberta para a próxima indexação.

## Continuidade

Em uma leitura de posições locais foram confrontados 468 registros de Subsystems, 164 de Interfaces e 170 de Platforms. Cada posição apontava para o nome indicado no arquivo e coluna registrados. É uma conferência de localização. A revisão semântica desta unidade limita-se às decisões descritas acima. Cada fila evolui separadamente. Conferir a revisão e o recibo incremental antes de resolver os impedimentos ou aceitar novas migrações.
