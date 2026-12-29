# AET-244 · custo de roteamento com a captura desligada

## Investigação e plano prévio

Base 1100ef62, árvore compartilhada. Escopo em [stages.rs](../../../src/platforms/macos/stages.rs), [piloto reservado](../../../tests/reconstrucao/stages_off.py), esta nota. [Revisão anterior](revisao_stages.md), [cobertura](prontidao_perfil.md). As afirmações seguintes derivam da leitura do código, sem estimativa temporal.

* timed:204 delega exatamente uma vez a timed_bytes:210. mark:260 compartilha a escolha, sem callback. Compilados com telemetry ambos passam por routing::current:183 antes de enabled:136. DESTINATION é um RefCell com Option de Rc e destruição TLS. Mesmo vazio há a tentativa try_with, o empréstimo e a checagem da opção. O clone de None não clona Rc. Em nenhum ponto este exame mede o custo da inicialização da TLS do sistema.
* Com v1 e v2 inativos, na base há uma consulta TLS e uma leitura atômica Relaxed por evento na configuração disponível D. A referência R sem telemetry possui só o teste atômico de v1. Com destino v2 na thread há uma consulta TLS por evento, clone do Rc e nenhuma leitura de ON na via roteada. Uma segunda atômica independente de ON adicionaria leitura compartilhada em D e ainda precisaria distinguir v1.
* enable:125 usa a primeira transição para ancorar o relógio, inclusive na herança em inherit:150. app_worker.rs:864 consulta enabled para o filho. O sink v2 nunca pode ligar essa propagação. Em core/app/profile.rs:82–107, observe instala o adaptador por escopo e o caminho ativo precisa preservar Location, bytes, retorno com empréstimo, restauração aninhada e exclusão entre threads. Nem Record::write, lock de OUTPUT, ID NEXT, relógios ou OPEN de v1 podem ser tocados em D. O trabalho passado pelo chamador e a avaliação dos argumentos são custos separados.

## Alternativa proposta para decisão

Reaproveitar uma única palavra atômica para a decisão. Bit baixo reservado a v1, restante conta threads com escopo instalado em passos de dois. Não publicar identificadores, ponteiros nem permissões nessa palavra. Fazer uma carga por evento, sem atualização por evento. Sem thread observada não consultar DESTINATION. Com v2 instalado, só o destino da própria thread decide o roteamento e tem precedência sobre v1. Se o sink for estrangeiro, preservar o bit v1 observado. Na instalação e retirada da primeira e última referência da thread, usar operações aritméticas atômicas que preservem o bit baixo e guard de Drop que restaure a TLS inclusive no unwind. A transição de v1 preserva a contagem. Nenhuma thread usa o indicador para acessar memória de outra thread. A palavra é um filtro de consulta, não uma autorização.

Custo previsto para D de uma carga em lugar de uma carga mais TLS. Com v1 isolado, evita TLS de v2. Com v2 local, acrescenta uma carga em cada evento e duas atualizações por escopo externo. Com outra thread observada ainda há TLS. Comparar essas quatro situações separadamente na AET-255, incluindo escopos curtos e concorrência com ativações alternadas. Sem conclusão em nanossegundos por contagem de operações. Reverter a seleção e a manutenção do contador em conjunto se houver regressão, alteração de ordem ou propagação.

## Matriz focal antes de editar o produto

R244-OFF1 test_disabled compila cópias do mesmo stages sem testes em R e D. Contar consultas reais ao slot, leitura de ON, relógios simulados, entrada no lock de saída, alocações novas e trabalho do chamador em timed, timed_bytes e mark. Verificar controle negativo com escopo local e retorno emprestado, retirar e confirmar retorno ao estado inicial. R244-OFF2 test_concurrent mantém dois destinos em threads distintas, saída intermediária, aninhamento com unwind intencional, marca no observador e em thread alheia, depois habilitação v1 durante escopo e nova consulta após sair. Exigir uma âncora e uma marca v1, nunca herdar o sink e nunca apagar v1 no Drop. Contar tentativas de acesso a TLS, sem as transformar em medida de duração.

Repetições afetadas na campanha — CAP1–3 em stages_limit.py extraem o corpo sem cfg(test), GATE1–2 em profile_gate.py carregam por path. P244-ROUTE tem harness privado em tdd_ponte.md. Não executar testes legados ou o benchmark ignorado.

## Execução e decisão

Em 1100ef62 mais este recorte, macOS 27.0 arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6. SHA-256 do piloto b2556f9c494a3c312fbfdfefb25c6c7d62bfc42c8cf4f23f0785eca307032926. Compilação isolada em diretório privado, Rust 2024, sem Cargo. Para reproduzir escolher um nome exato de cada vez, test_disabled ou test_concurrent.

```sh
case_name=test_disabled
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.stages_off.StagesOff.$case_name"
```

Recibos originais em ~/.local/share/aether-context-tools/logs, prefixo run-20261229-. Um unittest exato por invocação. Cada Red teve saída 1 por divergência da contagem, cada Green e Refactor saída 0.

| ID | Red | Green | Refactor |
|---|---|---|---|
| R244-OFF1 | 024232.udcuPWcI | 024258.4wz4n1Bz | 024318.unLjOSbp |
| R244-OFF2 | 024235.XsX5f8QA | 024259.V5H0X94e | 024319.Xnvj4fEh |

OFF1 executa 128 trios de eventos em cada build. R preservou 0 acessos ao slot e 384 cargas. D passou de 384 consultas TLS e 384 cargas a 0 consultas e 384 cargas. Em ambos houve 256 chamadas do trabalho e zero entradas no lock de saída, consultas ao relógio simulado, registros e novas alocações Rust observadas no trecho. O controle ativo viu três consultas e três entradas no sink, incluindo callback omitido e callback repetido com trabalho executado uma vez. O contador FRESH não contabiliza realloc nem alocação interna do runtime Darwin.

OFF2 observou uma consulta após sair do último destino e outra apenas com v1 na base, ambas passaram a zero. Dois destinos independentes e um aninhado mantiveram o roteamento. A exceção deliberada intentional unwind no filho é capturada e seguida de asserções de restauração. A divergência do Red era (1, 1) contra (0, 0), não o pânico controlado. A ativação dupla de v1 durante o escopo produziu uma âncora e a marca posterior somou um segundo registro, três consultas de relógio no total.

### Edição e repetição dos consumidores

Em stages.rs, enable:138 mantém swap de AtomicBool sem feature e usa fetch_or apenas com telemetria. enabled:162 testa somente o bit baixo. routing::current:211 recebe o estado já lido e dispensa TLS quando não há destinos. scoped:220 e Restore::drop:223 contam apenas instalação externa e retirada final, restaurando o destino antes de soltar o Rc removido. A contagem máxima de threads vivas é limitada pelo espaço de endereços necessário a cada slot, maior que dois bytes por thread. timed_bytes:249 e mark:300 compartilham routes:154 após Refactor, leitura única do estado com o tipo original em R. timed:243, formato v1, bloqueio, cota, v1 Outer::drop:274, Sink, attach, inherit e testes preexistentes mantidos. A leitura da palavra define o instante da escolha concorrente. O bit de v1 já ativo continua ativo ao sair de v2.

Repetições individuais sem alterar os pilotos, mesmo prefixo de comando com o seletor de cases.tsv. CAP1 024325.mzQgoXDi (nenhuma formatação extra, 640 consultas de relógio na saturação), CAP2 024326.UV64G7th (4096 registros), CAP3 024327.TQUovprA (4098 decisões), GATE1 024327.iMs8IutD e GATE2 024328.efmx864I. P244-ROUTE 024337.Abj228l5 usa o [harness de roteamento](tdd_ponte.md) em diretório privado com rustc --edition=2024 --cfg 'feature="telemetry"' --test, módulo sob platforms::macos e relógio v1 que recusa chamada. Executado somente --exact platforms::macos::stages::reconstrucao_stages::scopes_route_once_and_restore_after_unwind. Uma aprovação, três filtrados. Todos os seis recibos com saída 0. Nenhuma execução da biblioteca inteira.

Context Mode consultou stages, adaptador, notas e pilotos pelo índice local e processou trechos e recibos. A nota de prontidão recém-criada ainda estava fora do índice, usada por continuidade. RTK daily para revisão, status e estatística do diff. Conferência exata git diff --check em stages.rs sem divergência. Sincronização e ledger sob coordenação central. Sem validação de assembly ou comparação temporal nesta passagem.
