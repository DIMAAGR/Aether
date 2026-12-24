# AET-176 — Rede e operações de catálogo

**Estado** · Planejada para M11. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G6, G7, G10.3, G11, G12. Consultar [evidências de partida](evidencias/169/consumidores-g10.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2, K4, K5, K8–10) e [coorte M11](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-062](062-admissao-apks-terceiros.md), [AET-073](073-assinatura-apk.md), [AET-075](075-atualizacao-aet.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-139](139-chaves.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-168](168-auditoria-servicos-system-server.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

A conexão dos apps saiu daqui para a [AET-204](204-rede-dos-apps.md), no M07.5. Ficam nesta tarefa o catálogo, o download e a instalação.

## Subtarefas

- [ ] Distinguir consulta de conectividade, resolução de nomes, consulta de catálogo, transferência de APK e solicitação de instalação. Mapear cada operação do cliente F-Droid e dos demais consumidores observados.
- [ ] Ligar o estado de conectividade ao host sob demanda e a instalação ao mesmo contrato usado pela CLI. Preservar identidade e verificação do pacote baixado.
- [ ] Usar catálogo de teste versionado e APK próprio. Verificar pesquisa, download interrompido, nova tentativa e retorno ao catálogo. Conferir a versão efetivamente instalada e aberta.
- [ ] Exercitar indisponibilidade de rede, conteúdo incompleto, identidade divergente e cancelamento. Preservar a última instalação íntegra e retirar os observadores ao sair.
- [ ] Comparar tempo de consulta inicial e repetida com os mesmos dados. Contar reconexões, transferências e trabalho sem consumidores.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M11. A prova desta tarefa cobre somente seus contratos.
