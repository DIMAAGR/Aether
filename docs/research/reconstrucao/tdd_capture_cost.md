# AET-244 · Progresso do coletor apenas em testes

Base d8e5d2d2 em 28/12/2026. [Diagnóstico por método](revisao_telemetry_session.md), [ciclo da coleta](tdd_sessao_perfil.md) e [piloto](../../../tests/reconstrucao/capture_cost.py).

## Contrato e decisão

Em [session.rs](../../../src/core/services/telemetry/session.rs), o consumidor já mantém count para controlar a cota e informar Report.events. A única leitura localizada de Capture::collected ocorre na prova drains_and_reassembles, que precisa aguardar a saída do primeiro evento de uma fila unitária antes de encerrar o escopo pai. A publicação de cada incremento em um segundo contador compartilhado não tem consumidor no produto.

- Capture::start 76 mantém o Arc compartilhado de progresso somente sob cfg(test), inclusive os vínculos para a captura e a thread. Em ambos os builds permanecem o relógio, o prazo, a expiração, a thread de coleta e os canais reais.
- Capture::collected 138 permanece disponível em testes com a mesma assinatura e leitura Acquire. collect 157 mantém, em cfg(test), o parâmetro final &AtomicUsize e o store Release de cada evento aceito. A versão regular conserva somente o contador local da cota e o relatório.
- Limits::default 19, Owner::drop 65, Capture::producer 126, owned_producer 133 e finish 144 foram mantidos. O trabalho de backlog, a espera e a lógica de esgotamento do prazo não foram alterados. No Refactor, a criação dos dois vínculos ficou numa única declaração condicional e o motivo da sincronização consta junto ao campo.
- O módulo reconstrucao_capture permaneceu literal. SHA-256 do texto a partir da declaração do módulo antes e depois `001b85f0a26be47c5a4c5d0789c25f9d33ad3efb42b29379353d62956b0c223b`. Uma futura interface de progresso em produção precisaria justificar custo, ritmo e autorização de leitura. Não expor o contador interno como API de observação.

## Fixture e reprodução

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024. Atribuir a metodo o valor test_detailed ou test_aggregate_quota e executar cada caso separadamente na raiz.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.capture_cost.CaptureCost.$metodo"
```

Cada caso compila em diretório temporário duas variantes do mesmo piloto rustc com `--cfg 'feature="telemetry"'`, uma sem e outra com `--cfg test`. A prova compara o produto e o ramo de teste sem selecionar testes legados. Importa contratos, produtor, agregador e exportador reais. Obtém Mode do módulo de ativação, sem consumir reservas. Copia o módulo de sessão até o bloco das provas anteriores e redireciona seu import de atômicos para um adaptador local. Ele conserva AtomicBool e Ordering originais e conta construções e stores de AtomicUsize, encaminhando para o tipo real com a ordenação solicitada. A variante de teste exige que o contador atinja a cota antes de finish. A presença de um contador nessa variante protege contra uma instrumentação que deixe de observar o tipo em ambas.

Cada processo emite 128 escopos com três bytes e relógio fixo, numa fila de capacidade 128. O detalhado retém os 128 em sequência, com tempo próprio zero. O agregado retém sete, descarta 121, indica fragmentação e soma 21 bytes em um único método. Ambos exigem ausência de expiração e perdas do canal, contagem correta, JSON válido e igualdade byte a byte entre configurações dentro de cada execução.

| ID | Red | Green | Refactor | Construções e stores sem cfg(test) | Com cfg(test) em todos os ciclos |
| --- | --- | --- | --- | --- | --- |
| R244-COUNT1 | 193833.35juiVGh | 193853.OYm8Di1R | 193911.JD1oy3Tv | (1, 128) → (0, 0) | (1, 128) |
| R244-COUNT2 | 193836.jiDMMnUM | 193856.4UAYUUjz | 193914.lKVBPuRI | (1, 7) → (0, 0) | (1, 7) |

Prefixo local `run-20261228-`. Nos dois Reds o unittest saiu com 1 na última comparação de custo depois de passar os controles funcionais. Green e Refactor retornaram 0 com um caso cada. As contagens não representam todas as alocações ou os demais atômicos do canal, nem medem duração. Não houve Cargo, bateria ou validação integrada. Reverter apenas os condicionais deste contador caso se demonstre um consumidor necessário no produto.
