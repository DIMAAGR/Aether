# AET-249 • Serviço de propriedades e nomes de permissão

[Mapa das chamadas e decisões](revisao_property_service.md). Base 9d74936e. Processo por caso sob `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.property_service.PropertyService.test_NOME`. Rust 2024 isolado em pasta privada. Suspender se memória livre abaixo de 20%. Sem Cargo ou emulador.

| Caso | NOME | Hipótese e controles |
|---|---|---|
| R249-PSV1 | publication | Nenhuma alocação para nome de contexto já mapeado. Resolução e autorização em cada SET, recusa sem efeito, status ro., falha de publicação e durabilidade apenas após sucesso. Dublês isolam mapa, armazenamento e resolução. |
| R249-PSV2 | request | Uma reserva e nenhum crescimento para uma requisição v2 do cliente. Bytes exatos, sucesso, negação, resposta incompleta. Socket real, obtenção de direito substituída por clone do stream de teste. |
| R249-PSV3 | fields | Pedido curto v2 sem alocação de texto. Preservar valores longos até 65.535 bytes, excesso, truncamento, comando inválido, legado, durabilidade e quantidade de callbacks. |
| R249-PSV4 | groups | Uma materialização dos membros por grupo. Ordem, duplicatas, grupo fixado, extensão concedida, localização precisa, mídia parcial, armazenamento anterior a T, recusa repetida e ausência de aplicativo. |
| R249-PSV5 | install | Reter a String original da permissão normal na concessão. Preservar a solicitação independente, precedência do primeiro dono, falha sem publicação, bateria, assinatura, runtime e bits. Manifesto e parser sintéticos, máquina de decisão real. |

Os dois temas compartilham somente a disciplina do piloto e a revisão de posse de nomes. Nenhum acoplamento novo entre serviço de propriedades e permissões. Sem alterar API, política ou legado.

## Evidências locais

macOS 27.0, rustc 1.100.1. Prefixo dos logs `run-20261229-`. Memória livre consultada antes das invocações, mínimo observado 30%. Cada Red terminou em saída 1 na asserção de custo ou posse de nome. Cada Green e Refactor terminou em saída 0.

| Caso | Red | Green | Refactor | Observação |
|---|---|---|---|---|
| PSV1 | 004936.9GQNtz17 | 005043.TLHrAOUp | 005059.tvWjRCAL | 1 → 0 alocações na publicação simulada já mapeada. Autorizar novamente o pedido seguinte continua obrigatório |
| PSV2 | 004937.V8vBoAkD | 005045.6YHuxoGG | 005101.PriAxIfX | uma alocação, 3 → 0 crescimentos, bytes UTF-8 e respostas de zero a quatro bytes |
| PSV3 | 004938.mUzO4rn7 | 005045.hdKcpzLX | 005101.6C1XaeEe | 2 → 0 alocações no pedido curto. Nome de 65.535 bytes e valor de 129 chegaram intactos ao callback |
| PSV4 | 004938.YyCp1xeY | 005021.sMxotYur | 005102.5HvpDTfI | 4 → 2 chamadas a members em dois grupos elegíveis |
| PSV5 | 004939.1W0ZdjH3 | 005022.Fd68C9hb | 005102.mLMrzRtP | identidade da alocação original preservada em granted e projeção independente em requested |

A tentativa inicial de editar service.rs encontrou marcador duplicado em teste congelado. A guarda de unicidade impediu a gravação. Os pilotos PSV1–3 repetiram o Red contra a fonte ainda original (005018.v7OA7VSS, 005020.BBHVSmF4, 005021.oJoACwKl). A edição passou a localizar o bloco pela sequência de composição do cliente antes de executar o Green. No Refactor o tamanho usa três palavras u32, o armazenamento condicional de texto usa Cow importado e plan escolhe uma única coleção de origem para clonar os nomes de saída. Nenhuma asserção ou caminho de recusa foi relaxado.

O serviço real ainda abre e lê áreas e publica conforme a identidade atual. O custo medido em PSV1 isola o nome de contexto usando snapshot vazio e publicação simulada, sem medir o custo total da área. PSV2 usa socket Unix e substitui a obtenção do descritor por clonagem local. PSV3 não infere suporte a uma chave longa na política por mera aceitação no transporte. PSV4 usa nomes válidos e um predicado sintético de gramática. PSV5 simula respostas do parser de manifesto. Nenhum teste pretende demonstrar ganho de tempo de inicialização ou autorização completa de um aplicativo Android. Reverter por contrato se divergirem a projeção, os flags ou os códigos de status em integração.

Comparação de bytes em relação a 9d74936e preservou testes de service.rs, módulo de testes de permissões e permissions/tests.rs e toda a fonte de decisions.rs. Prefixos SHA-256 f40e89077fca, 2a1c88e33e2e, ed697a960206 e 608f67769fed. diff --check limpo. RTK para resumos Git, Context Mode para busca, inventário de consumidores e comparação de legado, leituras diretas dos trechos necessários para edição exata. Sem Cargo, dispositivo ou teste antigo. Sincronização central.
