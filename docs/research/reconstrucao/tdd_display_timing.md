# AET-250 · Tempo, configuração e apresentação

Plano sobre 3cd33622, [grafo](revisao_display_timing.md). A ordem é construir casos antes das alterações, executar Red, Green e Refactor isolados. Sem bateria. Fixtures sintéticas em diretórios temporários privados.

| ID | Seletor de DisplayTiming | Controle |
|---|---|---|
| DT1 | test_layout | Uma cópia necessária de locales para cada saída com duas configurações. Sequência, limites, orientação, janela, erro em dp, direção e meia densidade |
| DT2 | test_callbacks | Uma serialização por mudança observada. Máscara, ordem, falha intermediária, vetores independentes, cache e silêncio sem destinatários |
| DT3 | test_sync | Lista vazia ou com IDs descartados sem alocação e sem alterar consumo, objeto ou erro |
| DT4 | test_end | Mesmo contrato no fim de quadro e opacidade, preservar ausência obrigatória em Setup |
| DT5 | test_panel | Uma escrita lógica do corpo sem mudar marcador, descritores, efeitos em envio parcial, falha, bytes de overlay e modal ou aceitação pelo receptor |

## Registros de 29/12/2026

Apple Silicon, macOS 27.0, Python 3.11.6 e rustc 1.100.1, edição 2024. Reprodução individual por `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_timing.DisplayTiming.test_layout'`, variando só o seletor. IDs sob `~/.local/share/aether-context-tools/logs/run-20261229-`. Cada Red válido terminou em 1 na asserção de custo. Cada Green e Refactor terminou em 0 com um teste.

| ID | Red | Green | Refactor | Antes → depois |
|---|---|---|---|---|
| DT1 | 012751.IlXZdrsv | 012927.lgupZwi9 | 012949.rXnkSzpK | Inicial comum 1 → 1, desktop 3 → 1, resize 2 → 1 alocações com locale preenchido |
| DT2 | 012736.zAzU4TUS | 012930.0FxCP56g | 012951.yXUJEX2R | 3 → 1 serializações, zero se tamanho igual ou ninguém inscrito |
| DT3 | 012743.ZpZTcZeR | 012930.5PJJfbdA | 012952.zm6RyeZ6 | Máximo 1 → 0 alocações em 0, 1 e 64 IDs |
| DT4 | 012743.1FuzwmOQ | 012931.HUDTmMGE | 012952.74G3cIfJ | Máximo 1 → 0 alocações, mesma recusa de cauda incompleta |
| DT5 | 012843.mCQATzmz | 012931.WTNM6sCH | 012953.zURCnotq | 8 e 11 → 1 chamada ao escritor que aceita o corpo inteiro |

Antes do Red válido, a extração isolada de DT1 conservou pub(super) na raiz em 012734.wJNzzFKM e 012743.he9WdaRq. DT3 e DT4 tiveram visibilidade equivalente e omitiram o derive Copy de End em 012737.0iTLlkI1 e 012737.loXF8xAD. DT5 exigia Debug de Panel na verificação de EOF em 012835.iofRHODF. Corrigida apenas a montagem dos pilotos. Em DT2 a falha BrokenPipe no segundo inscrito é injetada e a terceira entrega continua obrigatória.

Green compartilhou o cálculo de tela sem criar atividade descartável, reutilizou o aviso de display, leu IDs sem vetor de i64 e agrupou o corpo little-endian do painel em até 48 bytes de pilha. No Refactor, a atribuição de tipo e sequência passou a standard_activity, com documentação das posses e dos campos. Não houve mudança de identidade ou relógio.

DT5 extrai as duas caudas de escrita e confere bytes, escritas limitadas a três bytes e WouldBlock após cada prefixo de corpo. O piloto simula a publicação de flight após sucesso no caminho modal. Um par Unix real envia os marcadores 1 e 3 com SCM_RIGHTS por Python e os corpos de 36 e 48 bytes, com um ou dois arquivos privados abertos para leitura. O emissor usa modo não bloqueante. O receptor usa Body e panel do macOS, com prontidão simulada e validação de memória substituída pela conferência de tamanho. Valida ordem dos descritores, pose, tamanho, base, dim e EOF no último byte. Não executa o sendmsg Rust, validação completa de memória, caminhos de GPU nem concorrência de sessão. A prova mede chamadas lógicas sob aceitação plena, sem garantia de uma única syscall sob pressão. Em ambos os formatos a recusa de escrita é terminal, sem reenvio de direitos.

RTK para estado e verificação de recursos. Context Mode para buscas por arquivo, chamadas, leitura e redução dos logs. Sufixos de testes comparados byte a byte com 3cd33622. vsync, window_focus e input_message permaneceram idênticos. Diff sem erro de espaços. Nenhum teste congelado ou Cargo executado.
