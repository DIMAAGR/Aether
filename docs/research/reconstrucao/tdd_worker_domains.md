# Abertura direta, autorizações e volume

Plano sobre 82643d44. Quatro recortes independentes. Reverter cada alteração no método se mudar as recusas, a ordem ou a proveniência. Nenhum ajuste de ABI, capacidade configurável ou autorização nova.

- WD1 em direct_domain::run. Contar EOF nos dois UnixStream reais com os pares remotos vivos e espera limitada. Preservar precedência em falha da atividade, espera do filho, aquisição, pânico do provedor e unwind do chamador. Encerrar também na saída antecipada, antes de aguardar a thread de áudio.
- WD2 na mesma função. Injetar escritor de stderr íntegro e com BrokenPipe, áudio com erro e resultado primário variável. Preservar texto e precedência.
- WD3 em binder_grants::validate_mounts. Contar coletas em Vec por linha e exigir zero. Conferir seis campos Unicode, proibições, integridade, duplicação, falta e excesso, rw e ro exatos, ordem dos erros.
- WD4 em volume::Lease::native_fresh_settings. Exigir um fstat explícito por extremo da consulta no diretório de usuário. Controlar modo, titular, tipo, troca de inode, versão, vínculo e prova, 16 candidatos e propagação de erros. Preservar reabertura após o último candidato e validações antes e depois. A identidade de root/data segue validada separadamente.

## Execução focal

macOS 27 arm64, rustc 1.100.1, Python 3.11.6. Para cada sufixo da tabela substituir NOME em `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.worker_domains.WorkerDomains.test_NOME'`. Um rustc 2024 por vez em diretório temporário privado via selecao.pilot. Registros locais com prefixo `run-20261228-`, stdout, stderr e código originais. Context Mode confirmou um teste por execução final. Os quatro Red falharam com código 1 e os oito Green e Refactor terminaram com código 0.

| Caso | NOME | Red | Green | Refactor |
|---|---|---|---|---|
| WD1 | cleanup | 235147.bmt6jcdo | 235201.vNMarPke | 235218.GBdFfEC1 |
| WD2 | diagnostic | 235148.SkvDQI5d | 235201.vYZffVWE | 235220.2D5m17c4 |
| WD3 | mounts | 235135.fp7uwKce | 235202.UhAu2HCh | 235221.RTd8iI4e |
| WD4 | settings | 235149.ZMQhy0RC | 235203.DSRf1RIY | 235221.l68qib4E |

Ensaios inválidos preservados. 235133.2wgI0Xfk e 235134.H4Nd7My0 tentavam configurar timeout após eventual shutdown e observaram EINVAL. Agora a preparação configura 200 ms antes de iniciar as threads. 235136.prtxoxyL tinha intervalo ambíguo na sintaxe Rust do dublê, corrigido antes de obter Red.

WD1 encontrou zero EOF em dois canais no pânico simulado de ANGLE. O guarda local StopAudio conserva as duas cópias até a liberação e as encerra também em retorno antecipado ou unwind. A prova extrai o escopo, usa canais e threads reais, substitui lançamento, provedor, filho e serviço de áudio. Verifica dois EOF em cada um de oito cenários, inclusive sucesso sem provedor, sem filho, erro de aquisição, falha de espera, atividade com erro concomitante, pânicos de lançamento, provedor e áudio. O gancho temporário silencia apenas a impressão dos pânicos simulados no processo isolado e é restaurado antes das asserções. A prova não mede a duração de um boot.

WD2 reproduziu pânico sobre sucesso com stderr quebrado. Escritor sintético em memória e com BrokenPipe simula a semântica de eprintln e writeln. O texto com LF foi preservado, assim como os erros de atividade, aquisição e espera. A falha de escrita é secundária. WD3 reduziu de três para zero as construções de Vec no exemplo de três linhas, instrumentando FromIterator. A função de digest é dublê determinístico para controlar igualdade. A produção manteve o hash inteiro. WD4 passou de três para duas consultas explícitas sobre o usuário no sucesso com dublês de arquivo, prova e vínculo. O contador exclui o trabalho interno de abertura e de Binding. Os controles rejeitam as 16 presenças, erro de consulta, recusa final da prova ou do vínculo e versão ou identidade divergente.

Refactor documentou as fronteiras nos três métodos, mantendo o guarda local, os seis campos fixos e o validador compartilhado. Limites e dependências em [revisão](revisao_worker_domains.md). Sem execução de legado, Cargo ou baseline.
