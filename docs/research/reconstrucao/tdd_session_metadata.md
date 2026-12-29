# AET-241 · Atualização dos anexos de uma sessão retida

## Plano de investigação e TDD

Leitura sobre f6f38697. A unidade anterior de [Focus](tdd_focus_version.md) atualiza a apresentação dos serviços. A lista de sessões tem sua própria chave. O produtor pode escrever o manifesto depois do início do worker (`src/core/app/activity.rs:755–809`), e uma saída pode ser descarregada ao encerrar. `interfaces/studio/src/collect.rs` adquire Sessions antes de Focus e só publica a lista se o Admin informar alteração ou se a aquisição precisar de uma primeira entrega. Nenhum novo watcher, timer ou scan de processo nesta unidade. O contrato é que a próxima aquisição já solicitada observe a atualização. Disparo automático sobre cada anexo histórico depende de outra decisão de orçamento.

### Grafo no Admin antes da alteração

Referências a `interfaces/admin/src/sessions.rs`.

* `Sessions::refresh` e `beat` (722–738) chamam `read` (739–787). O primeiro redescobre e trunca, o segundo pode usar os mesmos diretórios. `Journal::probe` e `Journal::read` (354–377) consultam activation.jsonl. Somente registros encerrados fora de scratch, com a mesma identidade completa do journal, podem reutilizar a posição do mapa. A linha é movida, sem copiar os eventos, mas até aqui seus demais campos eram congelados. A identidade por caminho importa quando entra ou sai outra linha.
* `Session::from_journal` (384–436) estabelece origem, duração, workers, estado e evidência de recusa. A falha de supervisão depende de supervision.stderr, primeira linha não vazia nos primeiros 4.096 bytes, com limpeza e tradução existentes. Se ausente, usar COLLECTED apenas quando o journal tem worker, coleta do Core e nenhuma retirada de prontidão. Reter esse fato sem refazer a varredura de eventos ao perder uma razão mais específica.
* `regime` (544–547) depende de regime.json, primeiros 256 KiB e reconhecimento por Regime::parse. Uma mudança de versão sem mudança observável não deve publicar novamente. A ausência, a corrupção e a recuperação são transições possíveis. O leitor de Ownership continua com seu limite próprio.
* `package` (595–619) tenta duas aberturas dos primeiros 65.536 bytes de activity-probe.stdout. Obter uma única amostra UTF-8, buscar primeiro visual e só depois a grafia genérica. Se não houver resposta, `registered` procura o último registro em lmkd.stderr do PID do último worker de Activity e `role` procura um cliente em authority.stderr, limitado a 1 MiB. Uma resposta de nível superior dispensa a consulta dos níveis inferiores até deixar de valer. Remover um anexo deve permitir rebaixar a origem.
* `owned` (806–826), `open`, `Session::adopt` e o Scan mantêm autoridade sobre a sessão viva. A derivação da lista deve respeitar essa permissão antes de abrir os anexos. Preservar os dados adotados quando o arquivo não fornece resposta, sem transformar scratch em entrada reutilizável. `Session::load` segue como leitura direta explícita de uma pasta.

### Pilotos novos

Com `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 env CARGO_PROFILE_TEST_DEBUG=0 python3 -B -m unittest -v tests.reconstrucao.session_metadata.SessionMetadata.test_NOME`. Um seletor por execução. BrokerReader monta o Admin real em pasta privada com Cargo offline, locked e -j1. A única parte importada da fixture de SessionCache é o prólogo com constantes, dados sintéticos e o medidor de alocação. Nenhum teste anterior é chamado.

| ID | Nome | Expectativa |
|---|---|---|
| R241-META1 | regime | Criação tardia, rename de mesmo tamanho e mtime, versão sem mudança visível, remoção. |
| R241-META2 | precedence | Papel do broker, último registro de PID, prioridade visual, origem genérica, UTF-8 inválido, retorno às alternativas e retirada. |
| R241-META3 | failure | Motivo específico prevalece sobre COLLECTED e sua remoção restaura o fato, sem aceitar texto após o limite. |
| R241-META4 | refusal | Link recusado no load e no cache, recuperação, diretório recusado, scratch privado não aparece na lista. |
| R241-META5 | reuse | Quatro alterações de atividade, quatro refresh estáveis, zero nova alocação do vetor de 4.096 eventos e conservação da identidade durante mudanças de posição. |
| R241-META6 | short | `Session::short` (466) deve retornar o maior prefixo UTF-8 de até oito bytes, inclusive antes de acento e emoji atravessando o limite. |

O leitor de lmkd.stderr deve preservar a validade UTF-8 de todo o arquivo como antes e o último registro correspondente. Usar streaming até o comprimento observado no descritor, sem teto arbitrário de linha nem corte de registros válidos.

## Execução local

macOS 27.0 arm64, rustc 1.100.1 (20ddd0171 2026-11-25), Admin 0.1.0+1. Evidências `run-20261228-`. Cada Red terminou com 1 na asserção indicada. Os demais encerraram com 0 e exatamente um caso Rust aceito por execução.

| Caso | Red e primeira divergência | Green | Refactor |
|---|---|---|---|
| META1 | 214248.BMB9WiO6 · regime tardio ignorado | 214417.4AyNdOBk | 214520.hp5OUDul |
| META2 | 214252.MQcKHcZC · papel tardio ignorado | 214427.CN4oFukF | 214525.bXr5VCNW |
| META3 | 214253.bIDd9vAO · motivo não substituiu o genérico | 214428.fzWiVQX6 | 214526.MWcBpyjU |
| META4 | 214254.GAndn7pv · leitura do link da atividade | 214429.A8FI2bT6 | 214527.AzpgcqMx |
| META5 | 214255.5AECpe1f · pacote novo ignorado | 214430.wUjY1uzK | 214527.2cOgO8G2 |
| META6 | 214304.0QO9I0j3 · panic ao cortar é no byte oito | 214431.FWn7mp8K | 214528.LrzuqxoX |

O Refactor ampliou META2 com uma linha contendo prefixo de 128 KiB antes de um registro válido, byte inválido posterior, restauração e remoção da fonte. O resultado voltou corretamente ao papel do broker na ausência de texto válido. Em META5 o medidor informou zero novas alocações do tamanho do vetor de eventos nas atualizações isoladas. A identidade do armazenamento se manteve inclusive ao inserir e retirar outra sessão. O contador não mede todas as alocações do processo nem a cópia que o Studio pode fazer ao publicar mudança visível.

## Decisões verificadas

* `Session::from_journal` (386) separa os campos derivados do journal dos anexos. Guarda a recusa e o PID da atividade antes de adoção. `Session::load` aplica os detalhes ao registro explícito. Na lista, `Sessions::read` (882) passa pela decisão original de `owned` antes dos anexos em sessão nova. Em acerto de registro retido a versão do journal e a posição continuam sendo verificadas, e o vetor de eventos segue na linha movida. Os valores do run adotado continuam valendo se não houver resposta dos arquivos.
* `Attachment::sample` (556) consulta o tipo e a versão sem seguir o último link. Reaproveita a resposta positiva contida em Session ou o fato de uma fonte válida não ter dado resposta. Uma mudança descarta a versão antiga. Abertura por `FileVersion::open`, leitura limitada ao comprimento observado e reconferência do nome após o consumo evitam confirmar uma leitura instável. Erro de abertura ou troca antes da confirmação deixa a entrada sem versão confirmada, apta à próxima aquisição. `Attachment::prefix` (581) mantém os tetos específicos anteriores e substitui o helper small.
* `Details::package` (610) tenta a cadeia só até o primeiro valor utilizável. Quando uma fonte superior assume, invalida as inferiores sem conservar uma segunda cópia das strings. `package` (728) usa uma única amostra para as duas buscas. `registration` (743) percorre o fluxo de LMKD até o comprimento observado, com um buffer reaproveitado por linha e última coincidência para o PID via `registered`. A memória pode crescer até o maior comprimento de linha e a leitura continua linear no arquivo elegível. O app sem worker não consulta LMKD.
* `Details::refresh` (633), `regime` (677) e `failure` (682) separam atualização da versão e mudança visível. Mudança de um arquivo não obriga reabrir os demais arquivos inalterados. O fallback de recusa retido não exige nova string a cada pulso. Uma consulta estável requer três sondagens auxiliares quando a atividade já resolve o pacote e até cinco quando há worker e ambas as alternativas entram. São contagens pelo fluxo, sem medição de latência ou tráfego. Não há inscrições ou descritores persistentes adicionais.
* `Session::short` (470) recua a partir do mínimo entre oito e o comprimento real até chegar ao limite válido de um caractere. Preserva a saída ASCII, o limite de bytes e a natureza de fatia emprestada. Não há normalização de ID.
* Preservados os contratos de parse, worker_step, Journal::probe/read, FileVersion::open, registered, role, Sessions::refresh/beat, owned, Session::adopt, open, identity e recent. Nenhum consumidor recebe um novo campo público. A revisão de metadados de uma sessão privada usa o mesmo limite de visibilidade anterior, sem afirmar isolamento de diretórios cujos ancestrais possam ser trocados concorrentemente. A versão protege cada arquivo e não constitui uma transação atômica sobre todos os produtores.

A reversão do cache de anexos deve manter os controles de arquivo regular, a recusa de link, a correção independente de short e o reaproveitamento do vetor de eventos. Reavaliar o custo de sondar as derivações se o número de sessões retidas crescer, com contadores de abertura e metadados separados. Não há alteração de ABI, política do Android ou controle no Settings. Não se executaram Studio, regressão legada ou bateria integrada.

A consulta local usou daily/RTK para resumos Git, ctx_resume e buscas por caminho no prefixo `aether-v1/d96463b6f8f59c6b/`. Extração de linhas por método via Context Mode, com leitura direta para edição e confirmação de falhas focais. Stats e verify encontraram 4010/4015 elegíveis, quatro fontes desatualizadas e uma pendente durante edição. O ctx_stats indicou 0% de retenção nesta sessão. Sem sincronização concorrente ou indexação dos logs.
