# AET-117 — Esclarecer o status do filho no teste de proteção MAP_JIT

**Estado** — Saída normal confirmada. Causa da ausência de SIGBUS segue em investigação.

Na repetição 87 da primeira série JIT da AET-105, o teste `published_code_is_not_writable_outside_the_window` esperava SIGBUS (10). O helper devolveu zero. A função traduz para zero os estados em que `WIFSIGNALED` é falso. A evidência disponível não contém o status bruto do filho. A origem e a etapa CLI compartilharam o mesmo executável da biblioteca. A repetição JIT da CLI e as duas séries finais do backend completaram 100/100 cada. [Ocorrência e identidade do executável](105-pilares-fisicos.md#movimento-da-cli)

O diagnóstico futuro deve distinguir os resultados de espera e saída do filho, preservar o log da primeira ocorrência (`run-20261206-221328.0N8UcNLq`) e registrar o limite de qualquer conclusão sobre a causa. A feature continua experimental e o critério de proteção continua exigindo SIGBUS. Esta pendência tem aceite próprio. [Escopo do MAP_JIT](093-publicacao-jit-experimental.md)

Na AET-106, a décima repetição JIT da segunda série observou o mesmo par 0/10. Log integral `run-20261206-223711.McljzWm8`. A revisão alterava a localização dos tipos de diagnóstico e supervisão. [Séries da AET-106](106-contratos-supervisao-diagnostico.md#ocorrências-de-estabilidade)

## Status bruto na baseline aprovada

O código parte de `f5d4a0d` e a documentação parte de `de07a1c`. A instrumentação fica em `#[cfg(test)]` e registra o status de `waitpid` e sua interpretação na falha. O filho, a operação sob teste e a exigência de SIGBUS permanecem os mesmos. Uma falha da espera recebe diagnóstico próprio.

No macOS 27.0 (26A428), com Rust 1.100.1, a sequência convencional de execução dos testes com a feature `jit-publication` obteve 43 sucessos e falhou na rodada 44. O pai recolheu o PID esperado. O status bruto `0x0000` decodificou como saída normal com código 0 e nenhum sinal. No código do filho, a única saída normal explícita é a chamada a `_exit(0)` após o retorno da operação sob teste. A ocorrência registrada reproduz o sintoma histórico e elimina a perda do status na tradução do helper como explicação para esta rodada.

A evidência estabelece a causa imediata da asserção. O status sozinho não identifica o mecanismo que permitiu a saída normal nem mede o estado efetivo de proteção no instante da operação. Os logs anteriores tinham apenas o valor traduzido e permanecem preservados. A verificação continua exigindo SIGBUS e a publicação com MAP_JIT segue experimental. Formatação, Clippy experimental e M00 passaram. [Manifesto dos logs](evidencias/117-validacoes.tsv)
