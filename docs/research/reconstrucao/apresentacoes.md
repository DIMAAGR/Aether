# GPU, exibição e retorno do aviso

[Cinco arquivos](apresentacoes.tsv) da [AET-214](../../../tasks/214-zephyr-frame-scheduler.md). Recontagem histórica do menu da Calculadora na build 191 e da fila forçada na 193. Nenhum patch aplicado. A grade deslocada e o controle de profundidade são intervenções de laboratório.

## A unidade é o identificador dentro de uma sessão

Em etapas-191, ler todas as linhas pace, separar gpu e shown, manter o ID inteiro e preservar as repetições. Em 55bfcf73^, presentation/panel.rs linhas 5–6 reserva os bits 62 e 61 para painel e modalidade. As duas famílias de IDs aparecem intercaladas. Ordenar pelo inteiro poria os modais no fim da execução. O formato Swift distingue a conclusão do comando e o callback do drawable. Na árvore inicial, android_window.swift linhas 2283 e 2405 usa presentedTime. Segundo a [documentação do Metal](https://developer.apple.com/documentation/metal/mtldrawable/presentedtime), zero pode indicar que a apresentação ainda não ocorreu ou que o quadro foi descartado.

| Recorte | Legacy | Zephyr |
|---|---:|---:|
| Registros gpu / shown | 258 / 258 | 252 / 252 |
| IDs comuns aos dois tipos | 257 | 249 |
| Base / modal | 228 / 29 | 217 / 32 |
| Avisos com when zero | 1 | 3 |
| IDs com uma exibição positiva | 257 | 249 |

Apenas o ID 1 é repetido em cada execução, sempre com a mesma recepção. Uma tentativa de inferir uma exibição por aviso acrescentaria quatro eventos ao total. Cada ID tem um único when positivo. Usei a última conclusão de GPU por ID e ordenei os IDs pelo recv. A primeira conclusão em lugar da última mantém as medianas de GPU nesses dois conjuntos. Não extrapolar essa propriedade a outros casos.

| Mediana em ms | Legacy | Zephyr |
|---|---:|---:|
| Recepção → callback de GPU | 1,2829 | 1,9160 |
| Recepção → exibição positiva | 31,0845 | 30,3391 |
| Exibição → callback da janela | 1,1805 | 1,2898 |
| Callback da janela → recepção seguinte | 1,119 | 1,839 |
| Intervalo entre exibições | 33,334 | 33,334 |

As três primeiras linhas usam todos os IDs válidos. As duas últimas usam 256 e 248 transições adjacentes. Nenhuma recepção seguinte precede o callback do ID anterior nesse recorte. O argumento em favor de investigar a espera da apresentação se mantém. Não há demonstração de um teto fixo, como já corrige a tarefa.

A publicação informa 1,29 e 1,95 ms de GPU e 1,1 e 1,9 ms até a próxima recepção. A recomposição acima não reproduz todos os arredondamentos. Se todas as tentativas de GPU entram, as medianas são 1,28725 e 1,92333. Excluindo janelas modais, o intervalo do callback à próxima recepção de base fica em 1,150 e 1,942. Esses são recortes diferentes. Registrar população e relação entre tentativas, quadros e janelas antes de comparar motores. Preservar inclusive o denominador de tentativas sem apresentação.

## Ensaios que mudam mais de uma condição

O patch de deslocamento fixa a primeira leitura do ambiente em OnceLock e restringe o valor a menos de 16.667 µs. Cadence::phase subtrai com saturação e deadline soma o deslocamento. A capacidade de aquisição continua calculada sem deslocamento. O teste incluído na proposta verifica uma grade de 60 Hz com 5 ms de deslocamento. A restrição de 16.667 µs deixa de representar um período em taxas maiores. Não usar esse limite fixo como contrato para monitores dinâmicos.

O patch de profundidade fixa uma vez o valor de AETHER_AHEAD na faixa 1 até AHEAD e força Pace::slow a retornar verdadeiro. Ainda exige leitura, antecessores lidos e ausência de redesenho ou composição. Comparar essas duas profundidades não testa a decisão automática de ativar a fila. Em profundidade-193 são quatro observações por combinação. O número mediano de quadros compartilhados passa de 337 para 335 na animação e de 378 para 418 na rolagem. As 16 linhas têm retorno zero, memória alternativa, recusas e fatais indicados como zero. Sem duração equivalente comprovada por intervalo, evitar converter volume em taxa ou em latência.

Evidências locais 151340.D1jW9xup para a descrição do campo de apresentação, 151406.3qalJI5j para as famílias de IDs e 151442.UKVMjhGL para a ordenação por recepção em 28/12/2026. Os cálculos usam as diferenças por par em segundos antes da mediana e convertem para ms ao final.
