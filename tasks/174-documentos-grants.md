# AET-174 — Provedores de documentos e concessões de URI

**Estado** · Planejada para M09. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G7.5, G8, G10.3, G12. Consultar [evidências de partida](evidencias/169/permissoes-g7.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K1, K2, K4, K8, K9) e [coorte M09](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-062](062-admissao-apks-terceiros.md), [AET-073](073-assinatura-apk.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-138](138-wal.md), [AET-139](139-chaves.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-171](171-volume-apos-reinicio.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Classificar abertura por provedor, seleção de documento, leitura, gravação e persistência por operação. Separar AppOps, permissão do pacote e concessão temporária de URI.
- [ ] Vincular documento, pacote, usuário, modo, duração e revogação ao proprietário já responsável pelo acesso. Preservar o volume privado ao reiniciar.
- [ ] Abrir, editar e reabrir um documento de teste. Conferir bytes no destino e verificar persistência apenas quando concedida. Comparar cancelamento com o Android de referência.
- [ ] Recusar escrita com acesso de leitura, outro pacote, outro usuário e acesso após revogação. Garantir que um documento autorizado não habilite o diretório inteiro.
- [ ] Medir descritores e cópias por abertura e o saldo após fechar o último leitor. Registrar o custo de atualização atômica quando houver escrita.
- [ ] Limited access em Photos and Videos: escolher itens, `READ_MEDIA_VISUAL_USER_SELECTED` com só esses itens visíveis no MediaStore, mudar a seleção no [Aether Settings](182-configuracoes-android.md) e pela CLI, e negar o que ficou fora.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M09. A prova desta tarefa cobre somente seus contratos.
