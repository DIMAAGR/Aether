# AET-241 · Versão e entrega de Focus

Plano sobre d83f6cd5 conforme [revisão](revisao_focus.md), antes da implementação. Provas exatas novas em `tests.reconstrucao.focus_version.FocusVersion` usam a fonte integral de collect.rs antes dos testes legados, a biblioteca Admin local pela montagem BrokerReader, sem GPUI ou varredura do host. O diretório privado de Cargo contém uma sessão sintética encerrada. Uma execução por nome com `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 env CARGO_PROFILE_TEST_DEBUG=0 python3 -B -m unittest -v tests.reconstrucao.focus_version.FocusVersion.test_NOME`, Cargo offline locked -j1 e seletor exato.

1. R241-FOC1 replacement força rename com tamanho e mtime anteriores, depois edição no inode existente e acerto imóvel.
2. R241-FOC2 balanced troca tamanhos em sentidos opostos e verifica ordem dos dois serviços e leitura de uma cena no mesmo arquivo.
3. R241-FOC3 ownership verifica inscrição antes da criação, JSON incompleto, anexação de proprietário, troca de mesmo tamanho e remoção.
4. R241-FOC4 refusal injeta link para outro arquivo da própria pasta, volta a um arquivo válido, troca por diretório e recupera a entrega com pulso limitado.
5. R241-FOC5 delivery descarta uma mudança antes de aplicar, reabre o mesmo snapshot, solicita atualização explícita e retira seleção.

O dono da identidade é Admin. Reusar FileVersion e limites próprios de cada anexo, proteger a abertura e conferir a versão após a leitura. O Collector decide entre reuso, entrega, invalidação e retomada. A aquisição não confere autoridade para observar outras sessões. Ficam para outra unidade as derivações internas do cache de Session e as séries de Frames.

## Resultados focais

macOS 27.0 arm64, rustc 1.100.1 (20ddd0171 2026-11-25), aether-admin 0.1.0+1 na fixture. Prefixo dos diretórios privados de evidência `run-20261228-`. Os cinco Red saíram com 1 por asserção do comportamento indicado. Green e Refactor saíram com 0, cada um com exatamente um teste Rust executado e aceito pelo adaptador.

| Caso | Red | Green | Refactor |
|---|---|---|---|
| FOC1 | 213203.1xKMVb2L · rename ignorado | 213337.q5l28r1A | 213450.hdtiXIZg |
| FOC2 | 213223.LNNFGXMH · troca compensada ignorada | 213347.YN5RohRu | 213456.87DBJSHv |
| FOC3 | 213227.dSQ3o9RO · manifesto fora da inscrição | 213351.KPpQEKZC | 213458.tSSh5dKI |
| FOC4 | 213228.z99iEEGU · leitura pelo link | 213353.It7c5tIp | 213459.N2yxMG1h |
| FOC5 | 213229.pIdrsUq9 · refresh reenviou Arc antigo | 213354.P8xKeBXh | 213500.YfHeBobl |

FOC4 ganhou dois controles no Refactor. Trocar o arquivo entre probe e read e criar dependência até então ausente invalidaram a leitura. FOC5 compara a identidade do Arc em uma nova aquisição e após atualização manual. Essa comparação demonstra reuso do resultado, sem medir a quantidade física de I/O.

## Decisão por método

* **Admin, sessions.rs.** `FileVersion::of` continua com dispositivo, inode, comprimento, modificação e mudança em nanossegundos. A visibilidade fica dentro da biblioteca. `FileVersion::open` concentra abertura não bloqueante sem seguir link final, regularidade e identidade do descritor. `Journal::read` usa o mesmo caminho e conserva validações de comprimento e nome depois da leitura. O teto de 8 MiB continua no probe do journal. `broker_lines` limita cada stderr aos primeiros 32 MiB e preserva a última linha sem terminador.
* **Admin, services.rs.** `FocusVersion::probe` exige diretório da sessão sob a raiz diferencial e compara o caminho canônico ao esperado no checkout. Os cinco nomes de `FOCUS_FILES` alimentam a observação e o plano de inscrições. Uma ausência confirmada tem posição própria no vetor e difere de um arquivo vazio. `FocusVersion::read` usa a identidade esperada antes de consumir cada arquivo e repete a sondagem do conjunto ao fim. A conferência final cobre inclusive criação de dependência inicialmente ausente. A montagem compartilha a leitura de authority e manager, nessa ordem, entre `Services::record` e `Scene::record`. Os métodos públicos read continuam disponíveis. `Services::file` e `Scene::file` usam o mesmo leitor de linhas. `Ownership::read` conserva o leitor de journal standalone. A amostra de Focus usa até 2.000.000 bytes do descritor validado e `Ownership::from_json` para extrair os mesmos campos. JSON incompleto não gera proprietário, e uma versão posterior pode trazê-lo.
* **Admin, windows.rs.** `Presentation::read` delega a `from_file` com o teto inicial de 32 MiB. `lifecycle_file` mantém os 4 MiB e comunica o resultado da leitura. A chamada independente de `lifecycle` conserva a semântica de processar o prefixo disponível em erro. Focus precisa do sucesso antes de guardar a amostra. Não houve alteração de Frames ou da geração de gráficos.
* **Studio, collect.rs.** `Collector::focus` exige ID, caminho, versão por dependência e epoch. Turno novo entrega o Arc estável, atualização manual invalida a chave. Na recusa ou alteração concorrente, limpa a informação anterior e `Collector::watched` sinaliza cobertura incompleta se há alvo selecionado sem amostra. A recuperação usa a cadência limitada do pump, sem notificação própria. Sem seleção elegível, mantém a retirada anterior. O tipo Focus é reexportado pelo Studio. O piloto PATH recebeu só adaptação da montagem para a lista do Admin e o tipo opcional da chave, preservando as asserções. A coordenação central assume a repetição PATH e SEL.
* **Preservados.** Seletores `focus_session`, `inspector`, `SessionChoice::pin`, identidade explícita da origem, `first`, `Methods::load`, campos de apresentação e análise de linhas continuam com os mesmos contratos. A decisão de rejeitar a amostra toda em erro evita misturar partes de origens diferentes. A entrega pode ficar temporariamente vazia se um arquivo estiver mudando durante toda a leitura.

## Alcance e custos

Por inspeção, na falta de cache com os dois stderr disponíveis a aquisição conjunta passa de quatro aberturas de conteúdo desses arquivos para duas e de até 128 para até 64 MiB de leitura lógica desses streams. No acerto ainda há sondagem das cinco dependências, resolução do diretório e nenhuma reconstrução das estruturas. No miss há sondagem final adicional e conferência do descritor. São verificações em momentos distintos. Não há medição de tempo, memória nem tráfego físico nesta unidade.

A versão é metadado, sem garantia de equivalência de bytes caso toda a identidade permaneça indistinguível. A conferência do caminho não equivale a um snapshot atômico de diretórios concorrentes. Uma alteração exclusiva de regime.json ainda reconstitui o grupo de logs. Para reutilizá-los separadamente sem clonar estruturas extensas, será necessário delimitar grupos e medir retenção por Arc. A etiqueta de regime e package do cache de sessões encerradas, a série de Frames e a navegação Graphics continuam pendentes segundo a revisão. O teste de inscrição confere o plano, sem executar GPUI ou o pump deste lote. Reversão conjunta dos consumidores e da chave de Focus deve manter a recusa de links e o teste de versão. Nenhum contrato Android ou opção configurável foi introduzido.

Roteamento com daily/RTK para resumos Git, retomada e consultas de fontes por caminho no Context Mode, processamento local de símbolos e conferência direta dos trechos para edição. O primeiro acesso ao índice durante a troca de HEAD recusou a revisão anterior. Após conferir status e revisão a consulta funcionou em d83f6cd5. Stats e verify indicaram 4000/4009 elegíveis e nove desatualizados durante alterações simultâneas. Sem sincronização paralela nem indexação de logs. O ctx_stats da sessão informou zero bytes economizados nesta sessão, métrica distinta de cobertura.
