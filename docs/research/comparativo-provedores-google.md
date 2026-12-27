# Vanilla, microG e Google Play Services original · matriz

O microG é o padrão **provisório**. O padrão definitivo depende desta matriz. Pedido do mantenedor em 27/12/2026, no [ADR 115](../decisions/decisoes.md#adr-115--importação-de-distribuições-gapps). Execução na [AET-231](../../tasks/231-play-services-originais.md).

**Vanilla** é o ambiente sem nenhum provedor Google instalado.

## Método

O da [AET-219](../../tasks/219-zephyr-benchmarks.md): mesma build, ordem ABBA, ao menos 5 amostras, frio e quente separados, mediana e dispersão, falhas preservadas. Memória pela soma do footprint de todos os processos da sessão.

## Resultados

“A medir” quer dizer que ninguém mediu. Não é zero nem aprovação.

| Critério | Vanilla | microG | Original |
| --- | --- | --- | --- |
| Compatibilidade: apps que abrem | A medir | Drive da imagem do SDK abre sem conta | A medir |
| Compatibilidade: Play Store original | Não se aplica | Para no provedor `gservices`, por falha do Aether | A medir |
| Conta | Não se aplica | Login feito pelo mantenedor. Permanece depois de reabrir | A medir |
| Token para app cadastrado | Não se aplica | Não provado | A medir |
| Primeira resposta, provedor fechado | Não se aplica | 10,91 s, N=3, de 10,72 a 11,91 | A medir |
| Primeira resposta, provedor aberto | Não se aplica | A medir | A medir |
| Memória parada e em uso | A medir | A medir | A medir |
| CPU parada, 10 minutos | A medir | A medir | A medir |
| Processos e despertares em segundo plano | A medir | A medir | A medir |
| Rede em segundo plano | A medir | A medir | A medir |
| Abertura de app sem Google | A medir | A medir | A medir |
| Memória de app sem Google | A medir | A medir | A medir |

[Evidência dos valores preenchidos](../../tasks/evidencias/231/README.md).

## Regra dos apps sem Google

Instalar um provedor não pode piorar um app que não o usa. Prova: Counter e OpenCalc, com e sem o provedor instalado, em pares ABBA. Reprova se a diferença passar da dispersão do Vanilla, se surgir processo do provedor ou se o app o abrir.
