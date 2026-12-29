# AET-241 / 244 · descoberta de descendentes e redução de vistas

## Plano anterior aos pilotos

Revisão de [session_usage](revisao_session_usage.md) em `96be9ceb`. VM1 seleciona children e snapshot reais com saída controlada de proc_listpids. Partir de 32 slots como o chamador. Validar retorno zero sem erro, errno residual, falha em zero e negativo, repetição por lotação, comprimento inválido e desaparecimento de filho entre descoberta e leitura. Limpar errno imediatamente antes da chamada, capturar antes de alocação ou formatação e restaurar o do chamador. Preservar fd_count e a propagação opcional de dados de FD. VM2 mede somente o trecho de shared_pages após construção do mapa e oráculo independente. Exigir mesmo resultado inclusive em grupos vazios, empates, vistas sobrepostas e valores máximos, sem criar novas alocações. Não alterar ABI ou critério de estimativa. Reverter isoladamente o ponto divergente se falhar em validação real.

## Decisões e resultados

Em [process/session_usage.rs](../../../src/platforms/macos/process/session_usage.rs) alterados `children` 25 e `shared_pages` 247. Mantidos `Process::same_instance` 18, `fd_count_from_bytes` 61, `fd_count` 71, `process` 97, `snapshot` 150 e `shared_bytes` 195. As linhas da revisão referem-se à base.

- VM1. A primeira observação com retorno zero e errno 13 produziu Ok([]) em Red. Agora o erro interrompe a obtenção da árvore naquele ponto. A saída legítima de zero bytes somente dá folha quando o errno dessa tentativa é zero. Em cada tentativa o slot da própria thread é limpo antes da consulta, capturado logo após e restaurado ao valor de entrada. O teste usa o slot real da thread e substitui exclusivamente a enumeração e a obtenção dos metadados de processo. Com buffer inicial de 32 PIDs, a tentativa cheia exige 64 na próxima, na qual ausência limpa e falha permanecem distintas. Verificados também retorno negativo, quantidade ímpar de bytes, excesso da capacidade e preservação de errno 22. Um filho que desaparece depois de listado continua ignorado por snapshot. Uma falha da enumeração não vira amostra de processo único.
- `fd_count` já limpa o slot antes da consulta e captura o código junto com o tamanho. Diferentemente de children, retorna cobertura opcional para uma dimensão isolada e não restaura explicitamente o valor anterior. A restauração acrescentada em children se restringe à consulta de enumeração. Não há promessa de preservar errno em toda a caminhada. A leitura de FDs e os critérios de aceitação permaneceram idênticos.
- VM2. O controle registrou uma alocação extra já com um objeto em Red. Green e Refactor produziram 0 novas alocações para 1, 2, 3 e 252 objetos. O conjunto com 252 inclui 251 objetos de quatro vistas e um objeto com contribuição nula. O teste confere ainda o mapa vazio. A redução mantém apenas a chave em curso, o maior segundo valor e o subtotal em u64. Não elimina os dois mapas necessários à estimativa anterior. O contador inicia depois de popular as vistas e conta alloc, sem atribuir desalocações ou tempo ao resultado.

## Reprodução

macOS 27.0, Python 3.11.6, rustc 1.100.1, edição 2024. [Pilotos](../../../tests/reconstrucao/session_usage.py) em diretório privado via selecao.pilot. Da raiz, substituir MÉTODO por um seletor por execução.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest tests.reconstrucao.session_usage.SessionUsage.MÉTODO
```

Prefixo dos recibos `run-20261228-`. Red por falha da asserção no programa Rust e código 1 no unittest. Green e Refactor com um teste OK em cada comando e saída 0.

|ID|Método|Red|Green|Refactor|
|---|---|---|---|---|
|R244-VM1|test_children_errno|223845.x2vtUelc|223917.z6mJ4nFJ|223931.2BVhsagD|
|R244-VM2|test_shared_pages|223848.0eYjRf8I|223920.6pLaYMBz|223933.hy3Eo9Is|

Os pilotos exercitam cenários sintéticos. Não houve consulta dos PIDs de terceiros, leitura de regiões, benchmark temporal, execução dos testes legados ou build do aplicativo por esta unidade.
