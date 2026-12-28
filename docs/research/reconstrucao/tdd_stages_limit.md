# AET-244 · Saturação do gravador histórico

Base d83a14e6 em 28/12/2026. Implementa o candidato 2 do [plano por método](revisao_stages.md) em [stages.rs](../../../src/platforms/macos/stages.rs). A operação medida, o formato v1, o caminho desligado e o roteamento v2 devem permanecer intactos.

## Hipótese e controles

No fluxo antigo, Record::write obtinha o único mutex de saída e avaliava self.line antes que Output::add testasse a cota. Depois do limite de 4.096 tentativas o PID ainda era consultado e uma String era formada para cada registro imediatamente descartado. O oráculo exige que nenhuma linha excedente seja formatada, inclusive quando várias threads chegam ao último lugar. Não alterar relógios, geração de IDs, restauração da pilha, anexação ou File::write_all.

[Pilotos focais](../../../tests/reconstrucao/stages_limit.py), Python 3.11.6, rustc 1.100.1 edição 2024, macOS 27.0 arm64. Na raiz, atribuir a metodo o valor test_buffered_limit ou test_concurrent_last_slot e selecionar cada caso em comando separado.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.stages_limit.StagesLimit.$metodo"
```

Em diretório temporário, selecao.pilot compila o módulo do produto antes do primeiro bloco de teste. O único ponto de contagem inserido no código de stages é a entrada de Record::line. Um dublê substitui clock_ns para contar leituras. O alocador de allocations.py registra alocações novas, excluindo realocação. Os comandos usam o gravador v1 sem a feature de telemetria. Cada piloto tem processo próprio para não reaproveitar ON ou OUTPUT.

| ID | Red | Green | Refactor |
| --- | --- | --- | --- |
| R244-CAP1 | 195238.XOBax1QR | 195254.SGpElPnM | 195303.Rud1r0Za |
| R244-CAP2 | 195240.BAP3aMi9 | 195256.nFxdF2VZ | 195304.Jc7tSNhz |

Prefixo dos IDs locais `run-20261228-`. Um caso por execução. Ambos os Reds chegaram à comparação de custo após confirmar a validade dos registros, com saída 1 do unittest. Green e Refactor tiveram saída 0 nos dois casos.

- CAP1 inicia com a âncora civil, preenche o buffer até faltar um lugar e admite um escopo com 42 bytes. Em seguida lança 128 pontos e 128 durações, verificando o retorno do trabalho. Formatações extras e alocações novas após o teto passaram de 256 e 256 para zero e zero. Permaneceram 640 leituras do relógio, uma por ponto e quatro por duração. Ao anexar, os bytes do arquivo foram idênticos aos do buffer anterior à saturação. A âncora permaneceu no início, o último escopo conservou o campo de bytes.
- CAP2 anexa um arquivo antes do último lugar e sincroniza oito threads por barreira. Oito relógios, uma nova linha admitida e 4.096 linhas ao fim. As formatações excedentes caíram de sete para zero. Não usar esse piloto para inferir justiça entre threads ou custo temporal do mutex.

## Decisões de CAP1 e CAP2 antes da revisão conjunta

**Alterados** Output::full 35, Output::add 40 e Record::write 95. O predicado de cota está em full. write o consulta dentro da mesma seção crítica que serializa a última linha e a gravação. add mantém sua defesa de limite ao ser chamado diretamente, inclusive pela prova legada. Para uma linha admitida há dois testes lógicos da cota no código-fonte, sem segunda aquisição do mutex. O benefício demonstrado é no caminho saturado. Não presumir que o compilador elimine o segundo teste, nem que os acessos ao relógio, à pilha TLS ou ao mutex tenham desaparecido.

**Mantidos** nanos 53, Record::line 79, moment 106, enable 120, enabled 131, attach 136, inherit 145, Sink::{timed 162, mark 169}, current 178, scoped 184, Restore::drop 187, timed 199, timed_bytes 205, Outer::drop 229 e mark 255. Motivos e fluxos indiretos na revisão original. Sem indicador global novo, mudança de autorização ou interface. Falhas de escrita e descarte por saturação continuam sem contador público v1. O trecho desde o primeiro cfg(test) tem SHA-256 idêntico antes e depois, `e4df2811bef117d0bcd6a7dc7f120120d2b0c043344ecd546ab1b431c555a29b`.

Sem Cargo, execução de bateria, testes legados ou validação gráfica. Medição com o gravador ativo abaixo da cota e com arquivos reais da aplicação continua pendente no lote. Para reverter, restaurar a condição de add e a escrita anterior na mesma mudança, preservando os novos controles de custo.

### Revisão da coordenação antes da integração

R244-CAP3. CAP1 e CAP2 confirmaram que o gravador saturado não formata. Na revisão conjunta, cada escrita aceita ainda testa full em write e em add com a mesma guarda. Contar avaliações no piloto isolado, inclusive no último lugar, na primeira recusa e em entrada textual direta. Exigir uma consulta por tentativa. Adiar a conversão para String até a decisão única em add, mantendo a entrada de texto exercitada pelos testes existentes. O contador observa decisões no fonte compilado com instrumento e não prova que o otimizador emitiria dois desvios. Reverter localmente se houver mudança na linha v1, cota ou ordenação.


Resultado CAP3 em test_one_decision, seletor igual aos anteriores. Red 195655.c5tL6mgz, 8194 consultas para 4098 tentativas, com aviso do caminho da fixture não usado. Green 195706.KYfztD3c e Refactor 195716.L0cjPh58, 4098 consultas, incluindo controle de ausência do arquivo antes de attach na última passagem. Repetição afetada de CAP1 195717.xFDu1ehY e CAP2 195718.NyfxgnOj, zero linhas extras e todas as expectativas preservadas.

Estado final em stages.rs. Output::full 35 é chamado apenas por add 42 dentro do lock obtido em Record::write 98. O argumento Into<String> posterga a chamada a Record::line 82 até a autorização da escrita via From<&Record> 106. O texto literal usado diretamente no teste legado continua aceito, com conversão para String quando há espaço. O produto passa a referência ao registro. Toda linha v1 aceita mantém uma formação e, com arquivo anexado, uma chamada a write_all. A ordem e o tratamento de erro permanecem os anteriores. Não há mutex extra, estado global adicional ou alteração em Settings.
