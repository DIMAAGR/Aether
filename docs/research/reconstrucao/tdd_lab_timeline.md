# AET-245 · renderização do painel temporal

## Plano anterior ao corte

Em [build_report.py](../../../tools/profile/build_report.py), `renderTimeline` acumula seis intervalos com fallback para zero. A CLI em [bench.rs](../../../src/interfaces/cli/bench.rs) e `parse_bench` em [collect.py](../../../tools/profile/collect.py) publicam nove. A ausência de spawn, attach e fin2act desloca os demais. A formatação geral com uma decimal também pode apresentar 1 µs do observador Binder como 0,0 ms.

Exercitar a função real do template em Node local, sem inicialização do DOM, com [dados sintéticos](../../../tests/reconstrucao/lab_timeline.py). LAB12 verifica limites por fonte e consultas independentes, preservação dos dígitos do relógio e precisão em µs. LAB13 compara nove intervalos com o total da referência, incluindo zero legítimo e frações. LAB14 exige indisponibilidade explícita ao faltar dado ou coerência, preservando as amostras instrumentadas. Se confirmados, corrigir apenas o painel e compartilhar a ordem com a visão geral. Reversão restrita ao gerador.

## Execução focal

macOS 27.0, Python 3.11.6, Node v24.11.1. A partir da raiz, substituir MÉTODO por um único nome abaixo em cada execução. `LabTimeline.render` extrai o script de `HTML_TEMPLATE`, confere o ponto de entrada, fornece apenas dados estáticos aos marcadores e passa o JSON de teste pelo stdin. Executa os helpers e `renderTimeline` originais. Não carrega o DOM, nem executa inicialização de página ou laboratório.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.lab_timeline.LabTimeline.MÉTODO
```

Cada ID abaixo tem prefixo `run-20261228-`. Cada Red teve uma falha de asserção e saída 1. Green e Refactor tiveram um caso OK por execução, saída 0.

|Caso R245|Método|Red|Green|Refactor|
|---|---|---|---|---|
|LAB12|test_independent_filters|215930.ZeSCus3p|220006.5qPJnENw|220027.kpvbFPs2|
|LAB13|test_complete_phases|215933.RU51fWXN|220009.BcNi1avQ|220028.jaZcwVio|
|LAB14|test_missing_and_invalid|215934.3ESbxYuu|220010.3YSy6Ui1|220029.whW9NPYs|

## Revisão por método

- LAB12 atravessa `parse_binder_and_qgk`, `_safe_sample` e a pesquisa de `renderTimeline`. Entram 251 ofertas, 252 marcas e 103 categorias. Permanecem 250, 250 e 100 com avisos de corte e 1, 2 e 3 omissões. Sem filtro e com cada uma das três buscas, os denominadores retidos, os dados exibidos e o carimbo decimal acima de 2⁶³ já estavam corretos. O Red veio de zero das 250 células com 0.001 ms. `binderTime` apresenta três decimais para ambos os campos do observador, conservando ausência como n/d. Preservados separação dos relógios, filtros e rótulos de amostragem.
- LAB13 recebeu seis títulos para nove intervalos. `OPENING_PHASES` alimenta a ordem de `renderOverview` e `openingChart`, com os campos e rótulos da visão geral. A referência 1…9 ms encerra em 45 ms. Um intervalo zero tem largura zero, e oito intervalos de 100000 ns somam 0,8 ms. A escala reserva espaço para a legenda do último intervalo.
- LAB14 mostrou gráfico sem referência. `openingChart` agora confere valid e rc quando presentes e requer total positivo e nove parcelas não negativas de soma idêntica, em ns inteiros seguros com conversão reversível. A validação reproduz a condição aritmética de `phase_result`, sem autenticar um bundle legado. Casos de ausências, falha, divergência de 1 ns, tipo textual, total zero e negativo preservam ofertas antigas saneadas e indicação de cobertura desconhecida, sem linhas de ativação brutas.
- A escala textual das fases continua em décimos de ms. Os testes cobrem HTML gerado em memória e a aritmética da referência. Não medem duração real, desempenho visual, eventos de navegador, pixels, leitura integral do bundle nem outros painéis. A apresentação percorre nove fases e as amostras limitadas. Sem mudanças no formato ingerido ou na exposição de configuração do runtime.
