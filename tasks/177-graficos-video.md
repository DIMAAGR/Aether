# AET-177 — Gráficos e apresentação de vídeo

**Estado** · Planejada para M12. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G9.9, G10.2 power, G10.3, G12.5. Consultar [evidências de partida](evidencias/169/janelas-g12.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K3, K4, K7–10) e [coorte M12](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-050](050-flutter-apk-release.md), [AET-119](119-substituicao-seletiva-componentes.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-142](142-janelas.md), [AET-143](143-quadros.md), [AET-145](145-transporte.md), [AET-146](146-escala.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-170](170-configuracao-de-compatibilidade.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Separar produção, aquisição de buffer, composição, apresentação Metal e sincronização com áudio. Identificar perfil, escala e formato por superfície. Reaproveitar a prova Flutter própria quando aplicável.
- [ ] Integrar as operações faltantes ao compositor e à saída nativa atuais. Limitar a manutenção da tela ativa à sessão autorizada e visível. Não iniciar um motor próprio.
- [ ] Reproduzir vídeo de referência com marcas temporais e interagir com uma cena determinística. Conferir quadros apresentados, escala e entrada em pelo menos dois perfis, antes e depois do redimensionamento.
- [ ] Ocultar e destruir uma superfície com trabalho pendente. Recusar buffer de outra geração, liberar o anterior uma única vez e preservar a segunda sessão.
- [ ] Medir intervalos entre apresentações, quadros atrasados, desvio audiovisual, memória física e atividade em repouso sob a mesma carga.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M12. A prova desta tarefa cobre somente seus contratos.
