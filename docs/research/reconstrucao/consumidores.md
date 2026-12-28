# Do nome de um serviço ao consumidor observado

[AET-241](../../../tasks/241-reconstrucao-core.md), fase 1 em 1ccb58cc. [Três fontes](consumidores.tsv) e [séries anteriores](series.md). A análise recontou dados versionados sem executar o coletor legado ou subir Android. Não extrapolar os resultados do Counter para toda a arquitetura.

## O que cada instrumento prova

1. service_inventory.py:22–65 classifica nomes como alvos de revisão, separa as linhas de início dos callbacks e conserva PID, thread e duração quando presentes no log. Um callback sem início é possível. A expressão regular no fim do arquivo lista posições na fonte pinada. Essas posições não são despachos.
2. O mesmo arquivo em 68–108 separa interesse de oferta. O interesse do manager pode existir sem endpoint. A geração no instrumento é nome mais instante em microssegundos, dentro de uma sessão. A primeira chamada calcula o instante da oferta a partir do atraso e exige que já exista. O identificador não é global e não aceita colisões simultâneas com o mesmo nome. O modo de linha de comando confere o hash do Java. O uso como biblioteca em service_consumers não passa pelo bloco principal de inspeção do Java.
3. service_consumers.py:25–48,86–110 exige papéis e ordem de um fluxo específico. A origem precisa concordar com PID e worker. O par emissor e código não pode se repetir entre os primeiros envios da mesma oferta. Os códigos 1598968902, 16777214 e 16777215 identificam metadados para o observador. O uso operacional exige outro código. Duração inclusiva dos callbacks não pode virar tempo próprio do serviço pela soma.
4. service_consumers.py:113–176 exige linhas testemunhas em ordem em vários processos. O relatório inclui o conteúdo dessas linhas, aceitável apenas no recorte de evidência controlada. A coleta futura precisa de campos permitidos e identificadores sem conteúdo de logs, pacote ou argumentos. service_consumers_test.py cobre várias recusas, mas deriva o fluxo válido do próprio FLOW. Uma prova nova deve declarar a ordem obrigatória de forma independente e admitir concorrência onde a ordem não for uma invariante.

## Recontagem por geração

[Capturas da AET-125](../../../tasks/evidencias/125/README.md), 13 inventários, 2.351 ofertas. A conta em run-20261228-132556.qaTnnfz6 conferiu geração única por nome e instante em cada arquivo, unicidade de emissor e código na oferta e coerência do marcador app com o PID da sessão. Em run-20261228-132312.Sf1HSvra os 1.459 atrasos foram não negativos e iguais ao instante do envio menos o da oferta. São **1.417 envios operacionais registrados**, 455 com marcador de app, mais 42 observações de metadados. São primeiros envios por chave, sem informar o número total de chamadas. Não houve oferta com apenas metadados.

| Destino sugerido pelo instrumento | Com despacho operacional | Sem despacho registrado |
|---|---:|---:|
| upstream | 169 | 1.987 |
| rust | 65 | 13 |
| qgk | 65 | 26 |
| host | 0 | 13 |
| removal-review | 0 | 13 |
| Total | 299 | 2.052 |

Dos 182 nomes, 180 aparecem nas 13 capturas. media.camera.proxy aparece em uma e textclassification em dez. Os mesmos 23 nomes têm operação nas 13 capturas. A ausência nos outros 159 nomes significa que o ponto de observação não registrou despacho. Pode haver inicialização obrigatória, registro de callback, acesso interno sem travessia Binder, prontidão exigida por dependentes, fallback ou consumidor fora deste cenário. A etiqueta qgk em um registro antigo não prova qual implementação o atendeu. Confrontar com [governo](governo.md), [autoridade](autoridade.md) e [Binder](binder.md).

## O que falta antes de recomendar uma ativação tardia

Vincular o ID da geração ao dono do endpoint, ao perfil, à classificação do pacote e às capacidades concedidas. Registrar a relação entre oferta, interesse sem resolução, primeiro envio operacional, efeito visível e revogação. Não serializar o Parcel. Comparar app único, app vizinho, instalação, reinício após recusa e consumidor que nunca chega. Preservar ordem de callbacks exigidos, custo de primeira demanda, interrupção com trabalho pendente e negação sob o mesmo UID em sessão diferente. Contrastar a latência economizada na abertura com a transferida à primeira operação. A avaliação não propõe excluir serviço só pela frequência.
