# Revisão da execução nativa

Esta revisão cobre a primeira prova no macOS ARM64. A CLI, o modo interno `__runner` e os caminhos públicos existentes da biblioteca continuam disponíveis.

Os nomes de diretórios abaixo documentam a revisão da primeira prova. A CLI atual fica em [interfaces/cli](../../src/interfaces/cli/mod.rs).

## Organização antes e depois

| Antes | Agora | Motivo |
| --- | --- | --- |
| `src/main.rs` interpretava argumentos, montava a chamada e apresentava os resultados. | `src/main.rs` entra na CLI. `src/cli/args.rs` interpreta o comando, `src/cli/call.rs` reúne os fluxos do pai e do filho, e `src/cli/mod.rs` despacha. | Separar a interface de terminal da preparação e execução do código convidado. |
| `execution/loader.rs` mapeava a imagem e convertia endereços em funções Rust. | O [loader](../../src/subsystems/execution/loader/mod.rs) continua dono do mapeamento e do endereço. O módulo [ABI](../../src/subsystems/execution/abi.rs) encapsula a chamada de zero a dois argumentos inteiros. | Manter a reserva viva e permitir a revisão da convenção de chamada em um só lugar. |
| O runner estava na orquestração da aplicação. | O [runner](../../src/subsystems/execution/runner/mod.rs) fica com o subsistema que carrega e executa a imagem. O [supervisor](../../src/core/app/supervisor.rs) fica na aplicação e delega a interpretação de sinais ao macOS. | Separar a execução no filho do controle do processo pelo pai. |
| A inspeção Mach VM e a reserva ficavam no mesmo arquivo. | A [reserva](../../src/platforms/macos/memory/mod.rs) possui o mapeamento, aplica proteções, mantém o cache coerente e libera a memória. A [consulta](../../src/platforms/macos/memory/regions.rs) encapsula a FFI Mach para observar as regiões. | Manter os detalhes da consulta privados ao backend sem dividir a propriedade da reserva. |

O ELF interpreta cabeçalhos e tabelas, identifica a ABI e aplica a admissão atual. A granularidade convidada de 16 KiB orienta o layout, `p_align` vem de cada segmento, e o tamanho da página do host é consultado em runtime. `SegmentFlags` representa o pedido do arquivo, `Protection` só representa combinações que o host pode aplicar segundo a política W^X, e `ObservedProtection` consegue registrar W+X se o kernel reportar essa combinação.

O loader importa `platform::memory`, e a plataforma seleciona o backend macOS. Uma interface substituível de memória ou processos faz sentido quando um segundo backend ou um teste de falhas a exigir. `Termination` e `Outcome` pertencem ao supervisor enquanto seus consumidores compartilham o mesmo protocolo. A leitura limitada do arquivo rejeita excesso, enquanto a captura do filho retém um prefixo e drena o restante. Cada limite fica com o seu fluxo. Um consumidor real de JSON ou de eventos de execução justificaria separar o relato textual do runner.

## Riscos e defeitos fora da refatoração

| Ponto | Evidência e próximo critério |
| --- | --- |
| Símbolos e segmentos públicos | `LoadSegment` e `Symbol` aceitam construção direta. `segment_data` pressupõe um segmento da imagem e calcula índices sem nova validação. `address_of` pressupõe que o símbolo pertence à imagem e usa subtração e soma sem checagem. A rota da CLI usa os valores do mesmo ELF validado. Uma revisão da API deve rejeitar valores forjados ou de outra imagem e verificar limites antes de calcular endereços. |
| Fronteira da chamada nativa | A função pública segura `runner::call` recebe um caminho e termina em uma chamada nativa. A resolução valida localização e tipo, mas o ELF não comprova a assinatura Rust/C nem o comportamento da função. Antes de expor essa rotina como API reutilizável, tornar explícito quem garante procedência e ABI. |
| Limites do arquivo e da imagem | `MAX_IMAGE_SPAN` também limita a leitura do arquivo. Os dois limites são de 64 MiB neste marco. Podem precisar de valores independentes quando surgirem imagens com BSS grande ou metadados fora dos segmentos carregados. |
| Consulta da página do host | `page_size()` converte o retorno de `sysconf` com `expect`. Um retorno negativo causa panic, e zero chegaria às operações de módulo. Uma revisão funcional deve propagar falha de consulta e testar ambos os retornos. |
| Propriedade de `object_name` | O contrato de mensagem prevê um direito de envio quando uma porta é devolvida. No código XNU publicado, `mach_vm_region` delega a `vm_map_region`, que preenche `object_name` com valor nulo no caminho `VM_REGION_BASIC_INFO_64` usado aqui. Isso não confirma um vazamento na prova atual. Se a consulta mudar, verificar a propriedade do retorno no caminho novo. [Contrato Mach](https://github.com/apple/darwin-xnu/blob/main/osfmk/mach/mach_vm.defs) · [Entrada de consulta](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/vm/vm_user.c#L1304-L1324) · [Caminho básico de 64 bits](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/vm/vm_map.c#L14782-L14827) |
| Timeout, recolhimento e pipes | O caminho normal de timeout mata e recolhe o filho direto. Uma falha de `try_wait` ou `kill` pode sair antes do recolhimento. O pai espera as threads de captura depois de esperar o filho. Se outro processo ainda mantiver um pipe aberto, a leitura pode esperar EOF além do timeout. Esses caminhos ficam fora da evidência de falha por sinal. [AET-003](../../tasks/003-validacao-cli.md) |
| Erros de diagnóstico | O runner descarta erros de escrita e flush. O supervisor também descarta erros de leitura dos pipes. Definir como a CLI sinaliza relato parcial e testar uma falha do escritor antes de reutilizar o relatório como protocolo. |
| Isolamento | O processo filho separa falhas como terminação por sinal. Acesso a arquivos, rede e IPC depende de controles do host. [AET-037](../../tasks/037-perfil-runner-macos.md) |

## Verificação no macOS ARM64

A baseline tinha 13 testes. A suíte agora passa 14, incluindo o novo teste de falha controlada no filho. As fixtures foram geradas com o NDK r28c. A chamada direta pela CLI com argumentos `2 5` retornou `2005` e mostrou regiões `r--`, `r-x` e `rw-`. O caso de falha mostrou `SIGTRAP` no filho e código de saída 5 na CLI. [Evidência AET-003](../../tasks/003-validacao-cli.md)
