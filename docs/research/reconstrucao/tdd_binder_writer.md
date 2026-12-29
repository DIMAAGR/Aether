# AET-245 · Gramática comum de recusas Binder em ea1c5ca1

## Decisão prévia

A [revisão dos consumidores](triagem_recusas_binder.md) identificou cinco serviços externos a Activity com o mesmo contrato de escrita. A produção de dados de sucesso e a decisão de recusar permanecem nos donos. O módulo `android::binder::refusal` recebe somente um Writer vazio com a exceção já selecionada. A decisão de esvaziar ou abandonar um Parcel parcial e seus offsets continua no chamador. Preservar domínio `activity.refused` em todos os clientes existentes. Para as demais autoridades usar `binder.refused`. A lista de serviços é fechada. O aviso sem exceção não cria resposta. Status de transporte, erro de serviço com inteiro adicional e contratos assíncronos ficam fora da unificação.

* R245-BWR1. Exigir um único dono da rotina de serialização, acessível no Binder. As cinco folhas e o transporte de Activity devem depender diretamente do contrato Binder. O escritor não conhece autorização, ciclo da sessão ou recursos gráficos. O diagnóstico só recebe campos permitidos e a mensagem só vai ao Parcel. Reproduzir TR, COPY2, RCL e DGR diretamente afetados.
* R245-BWR2. Exercitar os dois grupos de rótulos e o fallback com um literal desconhecido, em montagem privada com falha de escrita. Exigir uma gravação por erro e nenhum campo externo ao vocabulário. A [integração nas cinco autoridades](triagem_recusas_binder.md) recebe controles próprios.

A saída continua no processo da autoridade, sem configuração no Settings. Não acrescentar camada de registro ou roteamento. A reversão precisa preservar o filtro de campos mesmo que um domínio volte a cuidar da gramática. Evitar a criação de um observador ou a leitura de relógio para tratar o erro.
## Execução em 29/12/2026

Mac ARM64, macOS 27.0, rustc 1.100.1, Python 3.11.6. Recibos run-20261229-, um caso exato por `evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.binder_writer.BinderWriter.<método>`. BWR3 acrescentou o controle da categoria de E/S para oito saídas externas e cinco de Activity.

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R245-BWR1 | test_owner | 063755.05pbCnMn | 063928.kyObKIyV | 064508.TJuawdfg |
| R245-BWR2 | test_records | 063755.Z86LOPfl | 064033.x9RoB7XQ | 064508.p2nbycrS |
| R245-BWR3 | test_io | 063828.sMi9ZHll | 063928.BAHzyq6m | 064510.gwzgxAyt |

O módulo ainda não existia nos Reds. As provas usam Writer do produto, verificam bytes e linhas de recusa e aviso para dezesseis rótulos e um literal desconhecido, com sucesso e BrokenPipe no destino. O mesmo teste confere que o valor interno de um io::Error não sai no log. A rotina `label` distingue os dois grupos sem alocar. `report_io` seleciona as operações internas por lista fechada e reporta somente o tipo do erro. Os cinco grupos de folhas de Activity chamam o contrato Android diretamente, sem reexportação na fachada local. Nenhum dado de sessão é necessário no escritor.

Pilotos novos afetados, montados agora no mesmo caminho Rust com o módulo verdadeiro. TR1 e TR2 064038.QNJLE35L e 063928.YD9JODFt, RCL1–4 063928.D6WaOOUP, 064039.Md4bEKi7, 064039.F1ejGXev e 063929.BaEPVfO9. DGR1–3 e 6 de 064040.f3MhkLNS a 064041.Gucjiwvn. COPY2 064038.kbzR2fmj não compilou porque o LOG do dublê estava em outra raiz. Qualificar `crate::LOG` preservou os oráculos e passou em 064110.C7qsKEvU. Os quatro controles BRF, DVIEW3 e DA1–4 e os limites do ensaio estão [na nota dos clientes](triagem_recusas_binder.md).
