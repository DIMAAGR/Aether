# AET-173 — Reprodução e foco de áudio

**Estado** · Planejada para M08. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G10.2 audio, G10.3, G11.10, G12. Consultar [evidências de partida](evidencias/169/operacoes-g10.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K1, K4, K5, K8, K9) e [coorte M08](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-125](125-qgk-servicos-sob-demanda.md), [AET-136](136-workers.md), [AET-143](143-quadros.md), [AET-153](153-mediaplayer-system-server.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-156](156-binder-jni-canonico.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Distinguir a solicitação de efeito de interface da reprodução de mídia. Identificar chamada, cliente e rota de saída nas referências SoundPool e MediaPlayer da AET-153.
- [ ] Ligar extração, sessão, foco e saída ao proprietário de cada recurso. Criar rota apenas no primeiro consumo autorizado. Distinguir reprodução MIDI de acesso a dispositivos MIDI.
- [ ] Usar arquivo local com duração e conteúdo conhecidos. Comparar início audível, pausa, busca, retomada, fim e notificação de erro com a referência. Medir saída de áudio além do retorno do Binder.
- [ ] Rejeitar intervalo de arquivo inválido e cliente alheio. Interromper um de dois consumidores, verificar foco, sobrevivência do outro e retirada da rota após o último.
- [ ] Registrar tempo até a primeira amostra, falhas de alimentação e threads em pausa e após a liberação.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M08. A prova desta tarefa cobre somente seus contratos.
