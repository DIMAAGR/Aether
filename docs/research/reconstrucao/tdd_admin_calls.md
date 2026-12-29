# AET-241 · Admin, controles de chamadas

Em fce20bf4, [revisão de métodos](revisao_admin_calls.md). Plano anterior ao produto, primeiro corte em actions, faults e catalog. Pilotos Rust privados por nome em `tests.reconstrucao.admin_calls.AdminCalls`, sem Cargo, serviços, comandos externos de aplicação ou provas existentes.

* ADX1 test_capture. Comando inerte entrega stdout válido grande e erro controlado. Contar novas alocações grandes durante captura, preservar limite de 64 linhas, limpeza, concatenação sem separador e substituição de bytes inválidos.
* ADX2 test_denial. Contar campos consumidos, manter todas as decisões por máscaras, truncamentos e contexto.
* ADX3 test_group. Contar cópias explícitas de assinatura na construção do índice e grupos. Preservar identidade por classe e assinatura, primeira categoria, ordem estável, tempos e liberdade de destruir entradas.
* ADX4 test_judge. Contar visitas a cenários e comparar com modelo anterior para combinações de resultados, precedência de falha, limiar, prefixos duplicados e lista vazia.

Reverter por método em divergência. Nenhuma mudança em cache, credenciais, seleção de sessão, Inspector ou Traces.

## ADX1–4 · evidência

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024. Um nome por execução na raiz. Prefixo local dos registros `run-20261229-`. Red de cada seletor com saída 1 por custo observado após controles, Green e Refactor com saída 0.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.admin_calls.AdminCalls.test_NOME
```

ID | NOME | Red | Green | Refactor
---|---|---|---|---
R241-ADX1 | capture | 022246.1JPOvE7n | 022313.IgsHThde | 022419.kQ2CRDsE
R241-ADX2 | denial | 022248.QbjlM3LY | 022315.agaPUW45 | 022420.dZQNsqgt
R241-ADX3 | group | 022254.z9QREe7q | 022316.IEAmJ1A6 | 022421.Lv3PwL13
R241-ADX4 | judge | 022249.9yaZyfQU | 022316.1xAeIQOR | 022422.qryg56Rj

* ADX1. Com saída sintética de 120000 bytes, uma nova alocação de pelo menos 64 KiB passou a zero no sucesso. Exclui produção da entrada, realocações e custo do subprocesso. Refactor consultou status uma vez e evitou tornar a saída própria em falha sem stderr, com controle adicional.
* ADX2. Em linha com 4096 campos extras, 4101 visitas passaram a cinco. Mantida rejeição de linha incompleta, máscaras inválidas, acesso permitido e consulta de todos os bits.
* ADX3. A primeira montagem 022249.kPmHNQpy não compilou por faltar derive no recorte de Hit. Corrigida antes do Red válido. O aviso de visibilidade do dublê Fault também foi resolvido no piloto. De oito cópias explícitas da assinatura para três em cinco ocorrências e três grupos. Não inclui os clones internos de Fault retornados em Hit. Ordem em empate e posse dos resultados após descarte da fonte preservadas.
* ADX4. Nos 364 arranjos de zero até cinco cenários, maior excesso de visitas sobre o número de elementos passou de dez para zero. Refactor interrompe verificações de prefixo acima do limiar de parcial e mantém varredura de falhas. Prova de visitas, sem inferência de duração.

Revisão e estado com daily, pesquisa de fontes via índice, recibo, hashes e resultados processados no Context Mode. Sem Cargo, prova legada, sessão real ou benchmark. A revisão de refresh é exclusivamente estática.

## ADX5–6 · plano subsequente

R241-ADX5 test_meter usa a unidade completa de meter sem cfg(test) com leituras de uso, identidade e detalhes sintéticas. Dois ciclos de mesmo processo devem dar taxa. A reutilização de PID deve começar sem delta e a divergência entre duas consultas deve descartar a amostra antes de detalhes. Contar chamadas evitadas e verificar opt-in de threads, retirada e janela de histórico. Não prometer atomicidade entre chamadas FFI. R241-ADX6 test_gc mede alocações de cycle isolado e confronta add com pausas fracionárias, várias unidades, heap inválido e cauda inválida. Não publicar parcialmente nem mudar o agrupamento das somas. Reversão separada por arquivo, sem mudar API nem fixtures. Preservar runs::list por depender de dados vivos e por faltar sinal explícito de busca truncada.

Execução como ADX1, mesmo módulo Python, seletores test_meter e test_gc. Recibos locais run-20261229-. Ajustes de instrumentação prévios 022727.HuVu55eg (comentários internos no módulo extraído) e 022729.DpZR2Jbf (faltava separador após a medida de bytes). Red reais 022735.UjELpWpb e 022736.PiTdqoAk. A identidade alterada recebeu CPU 4e-5 e I/O 200 na execução, valores dependentes do intervalo. Na corrida simulada publicou um processo, chamou descritores uma vez e threads uma vez em excesso. cycle alocou uma vez para quatro pausas. Green 022753.NjLKaWJV e 022755.yNjuxd03. Refactor com chave local única e comentários de ordem e descarte, 022804.fEWu7NkG e 022805.9gGdz4gt. Em cada verde houve uma prova por execução, código 0. Zero detalhes na divergência, ausência de taxa inicial, zero alocações em cycle. A chave maior custa armazenamento por processo monitorado. A leitura de argumentos de filho em runs continua fresca e não reutiliza apenas PID. Não houve observação de processos reais.

## ADX7–8 · plano de confiabilidade em bench

Em src/interfaces/cli/bench.rs:467–501 o supervisor escreve stdout antes de decidir a validade pela saída do processo e pelo relatório completo. Com os canais preservados no mesmo bloco pode haver números válidos e recusa. R241-ADX7 test_refusal instrumenta launch, exige recusa sem materializar medidas, preserva o primeiro diagnóstico específico, contexto, ordem e ausência de tentativa em fragmentos incompletos. A prova fornece texto próprio, sem executar o comando. R241-ADX8 test_compare conta ordenações e confronta mediana e quartis com valores não finitos, amostras insuficientes, faixa tangente, pares, empates e separação, sem mudar ENOUGH nem exportar auxiliares. Reversão em bench.rs por método.

Recibos run-20261229-, mesmo isolamento de ADX1. Red 023030.APxQmSRN e 023032.bt5DvVRZ. O primeiro chamou launch cinco vezes incluindo bloco vazio, sem recusa no primeiro resultado. O segundo ordenou quatro vezes e retornou Same apesar da separação das populações finitas. O aviso de visibilidade do Regime fictício foi corrigido no dublê. Green 023117.IE50A84o e 023120.2sfHoDgf. Refactor 023128.KySGMTUG e 023132.Sfp3wHgA com construção do resultado antes da limpeza dos metadados e acesso ao mínimo do conjunto não vazio. Cada verde registrou uma prova e saída 0. O bloco misto agora preserva o diagnóstico, launch executa uma única vez e a comparação faz duas ordenações e classifica Slower na amostra de controle. Não houve medição de tempo ou execução de benchmark. A presença da recusa depende de os canais terem sido preservados no mesmo bloco. A mudança não reconstrói texto perdido nem associa mensagens por inferência.
