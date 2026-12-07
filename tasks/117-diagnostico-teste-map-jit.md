# AET-117 — Esclarecer o status do filho no teste de proteção MAP_JIT

**Estado** — Pendência independente, aberta para diagnóstico.

Na repetição 87 da primeira série JIT da AET-105, o teste `published_code_is_not_writable_outside_the_window` esperava SIGBUS (10). O helper devolveu zero. A função traduz para zero os estados em que `WIFSIGNALED` é falso. A evidência disponível não contém o status bruto do filho. A origem e a etapa CLI compartilharam o mesmo executável da biblioteca. A repetição JIT da CLI e as duas séries finais do backend completaram 100/100 cada. [Ocorrência e identidade do executável](105-pilares-fisicos.md#movimento-da-cli)

O diagnóstico futuro deve distinguir os resultados de espera e saída do filho, preservar o log da primeira ocorrência (`run-20261206-221328.0N8UcNLq`) e registrar o limite de qualquer conclusão sobre a causa. A feature continua experimental e o critério de proteção continua exigindo SIGBUS. Esta pendência tem aceite próprio. [Escopo do MAP_JIT](093-publicacao-jit-experimental.md)

Na AET-106, a décima repetição JIT da segunda série observou o mesmo par 0/10. Log integral `run-20261206-223711.McljzWm8`. A revisão alterava a localização dos tipos de diagnóstico e supervisão. [Séries da AET-106](106-contratos-supervisao-diagnostico.md#ocorrências-de-estabilidade)
