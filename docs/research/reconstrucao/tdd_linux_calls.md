# AET-241 · chamadas Linux avulsas

Plano em fce20bf4 antes da edição. Pilotos locais de `tests.reconstrucao.linux_calls.LinuxCalls`, um processo por seletor. Métodos extraídos com tipos sintéticos e contadores. Sem memória mapeada do convidado, transporte, rede, acesso a arquivos de sistema, sinais ou threads concorrentes reais.

* LCX1 test_time. Exigir zero alocações em gettimeofday e observar chamadas do relógio antes de SPACE, alias, ordem e falha na segunda cópia.
* LCX2 test_owner. Uma consulta de export sem clone, recusa por FD, O_PATH, identidade, usuário e grupo, propagação apenas para mesmo inode após delegação de volume.
* LCX3 test_line. Formatar sem crescimento da linha. Conferir data, larguras, UTF-8 inválido, mensagem binária, NUL, troca de dia, payload máximo e rejeições.
* LCX4 test_peer. SO_PEERCRED em 12 bytes sem heap, preservando precedência de inet, rede e endpoint, comprimento, alias e falha de escrita via write_sized.
* LCX5 test_stream. Medir buffers de escrita linear e vetorizada. Conservar ordem FILES e SPACE sem manter trava durante envio, limites, entradas vazias e erros. Remover intervalos auxiliares sem alterar os segmentos de write_vectored.
* LCX6 test_requeue. Evitar passagens de wake e movimento com contagem zero. Garantir validação de ambos os endereços e travas na ordem anterior mesmo no caso vazio. Conferir ordem, identidade e estado de cada espera inclusive destino igual.

Reversão por método se divergir retorno, momento de efeito, protocolo ou autorização. [Revisão](revisao_linux_calls.md).

## Evidências individuais

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024. Substituir NOME por uma linha por vez na raiz. Registros locais com prefixo `run-20261229-`. Cada Red válido saiu 1 na asserção de trabalho depois dos controles funcionais. Cada Green e Refactor saiu 0.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.linux_calls.LinuxCalls.test_NOME
```

ID | NOME | Red | Green | Refactor
---|---|---|---|---
R241-LCX1 | time | 021640.DMM2LcbD | 021726.jy0q1dH2 | 021809.Xt70PDQi
R241-LCX2 | owner | 021642.NUYHXiLV | 021728.QAhIAZTC | 021811.UUbfMZfm
R241-LCX3 | line | 021643.WQhri9pl | 021729.a3YwJel5 | 021812.MkdCqvAX
R241-LCX4 | peer | 021657.bKu8MV7z | 021730.SVwsGO0h | 021813.NCGAoZbM
R241-LCX5 | stream | 021657.cEtdA0WG | 021730.sr6ngDlp | 021814.LKf01yj9
R241-LCX6 | requeue | 021645.1Puchd36 | 021731.MQUNU0HO | 021814.CjsuHZ20

As primeiras montagens LCX4 021644.hbWYqzEk e LCX5 021644.zlXl4Qj7 falharam antes da execução por visibilidade de funções no piloto. Restaurada a visibilidade pub(super) no módulo sintético e repetidos ambos antes de editar produção. Não contadas como Red.

* LCX1. Três alocações frescas para zero, inclusive resultado correto em saída sobreposta. Testada preservação da primeira escrita após falha de cópia na segunda. A consulta à fonte precede aquisição de SPACE e não ocorre sem saída de tempo. Refactor simplificou a iteração.
* LCX2. Duas consultas e uma alocação para uma consulta e zero alocações no sucesso. O dublê verifica delegação anterior, erros e aliases de dois inodes. A prova não acessa xattrs.
* LCX3. Uma alocação da linha preservada, cinco crescimentos para zero com tag válida e payload máximo. Rótulo inválido ainda pode demandar armazenamento da conversão com perdas. Verificados PID mínimo, nanos u32 máximo, virada do ano e texto não UTF-8. Refactor nomeou a reserva fixa.
* LCX4. Uma alocação para zero com as três palavras. write_sized real valida truncamento, alias e escrita final do comprimento total, sem depender de endpoint vivo. Refactor reaproveitou bytes de UID.
* LCX5. Alocações frescas de fluxo escalar, propriedade escalar, log vetorizado, propriedade vetorizada e fluxo vetorizado, na ordem do piloto. De [3,3,4,4,4] para [1,1,3,3,4] no primeiro Green. Novo critério de reaproveitamento do vetor decodificado deu Red 021746.wCqKeADw e Green 021754.uVA93M2h com [1,1,3,3,3], preservado no Refactor. A reutilização interna por collect é observada nesta toolchain e não é garantia da API Rust. O teste compara segmentação com entrada vazia intermediária, retorno parcial, interrupção, erro de cópia, limites e ausência de locks de FILES e SPACE em envio.
* LCX6. Visitas às filas em quatro combinações de wake e move com contagens (0,0), (0,1), (1,0), (1,1), de [8,8,7,7] para [0,4,4,7]. Dois endereços validados e uma entrada na trava da fila por operação válida inclusive sem trabalho. Identidade Arc, ordem e ready verificados também com origem igual ao destino. Sem agendamento, espera nativa ou inferência sobre corridas reais.

As alocações frescas excluem realocações. Apenas LCX3 contabiliza crescimento separadamente. Sem dados de latência ou extrapolação. Daily para estado, Context Mode para busca, grafo, contagem, diffs e inspeção dos resultados. Leituras diretas localizadas para conferência e edição. Diff sem erro de espaços. Não executados Cargo, testes anteriores, benchmark ou integração. Registro central e sincronização a cargo da coordenação.
