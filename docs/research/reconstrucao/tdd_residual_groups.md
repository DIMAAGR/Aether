# AET-252 e AET-244 · Repetições entre donos em fe76cecc

Na comparação 060911.Ll34z0yA, sete grupos estruturais novos demandam decisão. Quatro são provas com oráculos separados. Os nomes de estado do Admin pertencem a contratos distintos. Unificar a grafia mudaria a exportação. Os dois restantes admitem uma implementação compartilhada.

* R252-RES1. `Manifest::installed` usa uma fatia em cinco pontos. `Inventory` usa referências e iteradores em outros cinco, inclusive alternativas aninhadas. O codec deve receber o destino, enumerar uma vez e emitir só os delimitadores. O chamador mantém campos, escape, versões, ordem e custo de cada item. A leitura `Details::take::list` valida entradas e fica independente. Controle com iterador consumível, vazio, listas aninhadas e contagem de alocações novas no destino pré-reservado. Conferir bytes, recusa e custos nas provas MAN e CATX. Reverter juntos os dois clientes e o escritor.
* R244-RES1. `TrackingAlloc` escolhe o método de System segundo o contrato do chamador. Só após a chamada, `alloc` e `alloc_zeroed` podem dividir o registro do ponteiro. Nulo não entra na guarda. Desligado não deve consultar a thread. Ativo exige uma consulta por sucesso e saldo zero após liberação. `realloc` tem uma transação anterior à chamada e precisa tratar reuso e falha, portanto fica separado. Testar com os adaptadores privados de DAR, sem instalar alocador global no processo de controle. Reversão no módulo macOS.

Hipótese restrita à redução de implementações. As contagens de visitas e os saldos devem se manter. Não se presume ganho de latência. Sem nova configuração, sem efeito no Settings ou na ABI convidada.

## Execução focal em 29/12/2026

macOS 27.0, ARM64, rustc 1.100.1, Python 3.11.6. Em cada prova, `evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.residual_groups.ResidualGroups.<método>` com a máscara original restaurada. Recibos `run-20261229-`.

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R252-RES1 | test_array | 061549.SqttcBMc | 061614.sKf72a4o | 061657.BDOQjPlD |
| R244-RES1 | test_tracking | 061549.MSHuXxOT | 061616.dqBIeriN | 061659.WQ4nLX21 |

Em Red a primeira cópia de `list<T>` e os dois acessos diretos a `Guard::active` falharam nos controles estruturais. Na versão compartilhada, três valores e uma sondagem de término produziram `prefix:[[0,1],[],[0]][]` sem alocação nova depois da reserva. O escritor fica privado ao crate com keystore, única configuração dos dois clientes. CATX3–6 061700.PaF3nKQj, 061701.VDEnZfP3, 061702.8zqfco0S, 061702.52UqmmoM. MAN1–2 062144.2lmpG3Qc e 062146.aBTnLkFF. P252-01–03 e R246-JSON1–4 de 062146.m9GC0Qmi a 062149.VYJbAh6M. A montagem dos dois pilotos de domínio inclui agora o escritor do codec.

No caminho macOS, zero consultas sem perfil ou com ponteiro nulo, duas aquisições com 32 bytes, duas liberações, 64 bytes vivos no pico do caso e saldo zero. DAR1–3 e AS1–3 de 061703.fVmRqRrQ a 061705.T92Y9mY8. A [especificação de GlobalAlloc](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html) exige manter a propriedade do bloco original quando falha o redimensionamento. O auxiliar não é chamado nessa transação. Os pilotos controlam o contador de thread e o sistema de destino, sem inferir custo no processo do aplicativo.
