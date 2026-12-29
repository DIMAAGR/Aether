# AET-241 · privacidade da sessão temporária na retirada

## Plano anterior ao corte

Árvore sobre `5fed4a97`, incluindo alterações concorrentes fora de `owned` e `Session::load`. [Revisão dos consumidores](revisao_dashboard_frames.md). A etapa Ended pode ser inferida antes do descarte do diretório. `sessions.rs::owned` retornava sem checar execução privada quando o diário indicava retirada ou interrupção. `Session::load` também lia auxiliares diretamente.

Em [sessions.rs](../../../interfaces/admin/src/sessions.rs), separar permanência do diretório e vida do processo. Para temporários com workers exigir um único dono público conhecido por PID **e** início mesmo na retirada. Não adotar novos processos depois da saída. Evitar cache adicional e manter resolução anterior a `Details::refresh`. Sem worker e sem conflito, preservar a abertura e interrupção exigidas por SC3. A API avulsa sem varredura deve recusar diretório de trabalho antes de acessar o diário. Verificar aliases. Reverter apenas os pontos de decisão se um consumidor público comprovado exigir outra forma de acesso, mantendo a recusa privada.

[Fixtures novas](../../../tests/reconstrucao/scratch_privacy.py). SCRATCH1 cobre retirada, interrupção, perda do dono, limpeza e preservação de pasta pública. SCRATCH2 exercita ambiguidade, PID reutilizado, ausência de vínculo e proprietário confirmado. SCRATCH3 distingue a leitura explícita de evidência definitiva do acesso sem contexto. Pilotos privados no diretório temporário de `BrokerReader.run_case` com dependências de Admin offline e lock preservado, um seletor por vez.

## Fluxo e decisões

- **Alterado** `Session::load` (382). Não encontrei leitor avulso que dependa de scratch público. Os usos verificados em `interfaces/admin/tests/reconstrucao_gates.rs`, `session_cache.py`, `session_metadata.py`, `frame_source.py` e `focus_version.py` apontam para registros definitivos. Rejeitar temporário antes de abrir. Nos demais diretórios conferir nome canônico contra caminho de trabalho para recusar alias estático por link. Resolução avulsa paga uma canonicalização e consulta de diretório atual. A listagem permanece no caminho de `from_journal`.
- **Alterado** `owned` (970). Diretório definitivo continua independente da enumeração local. Em scratch com workers, a busca verifica PID positivo, início conhecido e `Run::owns` (runs.rs:42). Sai no primeiro dono privado ou segundo candidato. Para primeiro dono público verifica os demais antes de adotar. Custo máximo proporcional às comparações de workers com processos de execuções candidatas. Sem nova varredura do host, cópia dos eventos ou retenção de motivo de recusa. Adotar processos permanece exclusivo de Live/Closing. Um vínculo ambíguo em qualquer ordem bloqueia o item. O último recibo temporário pode deixar de aparecer quando o processo some. O diretório definitivo continua visível após publicação.
- **Mantidos** `runs::parse/list` (50,101), `sessions::open` (542), `Session::from_journal` (391), `started` (533), `Sessions::read` (895), `Details::refresh` (642). A execução privada não fornece alvo, mas pode fornecer papéis de processos. O levantamento do host pode perder o processo. O diário permite distinguir terminal, interrupção e vínculo. `started` tenta recuperar o início ausente somente se o instante bater com o lançamento. A lista precisa ler o diário para formar o vínculo, mas só consulta anexos após elegibilidade. O cache de encerradas continua excluindo scratch. Após transferência para o diretório permanente valem as regras já existentes de evidência. A janela até `Scratch::drop`, as rotas `LaunchLogs`, Studio e dashboard estão no [levantamento](revisao_dashboard_frames.md).
- **Limites**. SC3 requer que, sem workers nem processo privado observado, um diário preliminar apareça inclusive como Interrupted. Mantida essa exceção sem reivindicar autenticação do dono. Em Ended sem workers, recusa. Um scan incompleto antes do primeiro worker continua sem prova independente de privacidade. A checagem de caminho avulso não imobiliza todos os diretórios ancestrais contra mudanças concorrentes. O teste usa registros fictícios e `Scan` injetado. Não simula toda a troca do sistema de arquivos nem um lançamento real. Não alterei Frames, dashboard, CLI, protocolo ou opções de Settings.

## Evidência e reprodução

macOS 27.0, Python 3.11.6, Cargo e rustc 1.100.1. Reutilizado o preâmbulo das fixtures SC, sem executar seus métodos como parte dos novos pilotos. No diretório raiz substituir SELETOR por um único sufixo da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest tests.reconstrucao.SELETOR
```

Prefixo comum dos recibos `run-20261228-`. Red saiu com código 1 por falha da asserção Rust alimentando o unittest. Green, revisão de clareza do predicado e controles saíram com código 0, um caso Rust exato e um unittest por recibo.

|R241|Seletor|Red|Green|Final|
|---|---|---|---|---|
|SCRATCH1|scratch_privacy.ScratchPrivacy.test_terminal_privacy|220729.kCdzi2nr|220749.BPUowckD|220817.jKQ54F08|
|SCRATCH2|scratch_privacy.ScratchPrivacy.test_ownership|220733.hkgFJFZm|220759.kyzheonI|220829.C0r4bAgA|
|SCRATCH3|scratch_privacy.ScratchPrivacy.test_direct_load|220735.DgEUcdTi|220802.mstn3Oj6|220834.ItOV6dzT|
|SC3|session_cache.SessionCache.test_live_privacy|—|—|220838.xz8ueGZa|
|META4|session_metadata.SessionMetadata.test_refusal|—|—|220841.JP0UFIEm|
|SC1|session_cache.SessionCache.test_same_length|—|—|220843.le5hL6US|
|SC4|session_cache.SessionCache.test_invalid_candidates|—|—|220846.R9UPjuBD|

SCRATCH1 encontrou duas sessões em vez da única definitiva permitida. SCRATCH2 manteve a linha após correspondência simultânea pública e privada. SCRATCH3 aceitou acesso sem contexto. Os novos controles também verificaram perda de dono, encerramento legítimo, inversão de ordem, dono duplicado, início nulo ou trocado, interrupção pública e caminho por link. Nenhuma expectativa anterior foi modificada.
