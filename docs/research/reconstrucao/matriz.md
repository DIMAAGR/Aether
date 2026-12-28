# Validação e reversão da reconstrução

[Plano](plano.md) · [Diagnóstico e quadro antes/depois](diagnostico.md) · [Tarefas](../../../tasks/README.md#migração-do-core-e-revisão-do-qgk). Esta é a especificação de provas futuras. Todos os resultados da reconstrução estão **pendentes**.

## Referência e isolamento da suíte

- A base desta campanha é [977a6640 com 18 arquivos locais](base.tsv). Guardar a diferença privada sem publicá-la. Na retomada comparar hashes e origem antes de tocar qualquer arquivo. Identificar mudanças do mantenedor e preservar integralmente os blocos originais, inclusive os ainda sem commit. Nunca atribuir sua autoria à migração. Usar área de trabalho separada com a mesma base para os controles. Registrar commits com dono, IDs e dependências. Não incorporar alterações alheias em commits de documentação ou em um revert.
- A referência integral de 23/12 é [M00](../../engineering/baseline-m00.md#L81), run-20261223-134458.KcGEk6Db. Foram 1.001 convencionais e 78 classificações esperadas, com 67 equivalentes, dez conhecidas e uma divergente. A entrada externa sem insumo continua separada. A abertura tem 79 IDs diferenciais com `resource_file_parts`. Não usar essa referência como selo da revisão atual.
- [Inventário histórico](legado.tsv) com 1.826 marcações Rust, 424 Python e 79 diferenciais em 438 arquivos. Proteger também cenários, scripts, exemplos, verificadores, drivers e expectativas fora dos padrões, inclusive [governança](governanca.md), [19 scripts no primeiro grupo](diferenciais_af.tsv), [22 no segundo](diferenciais_gz.tsv) e [dois em imagens](imagens.tsv) entre os 43 Shell da raiz diferencial. São entradas de diferentes naturezas. Só a enumeração por alvo e perfil identifica os casos executáveis.
- Congelar hashes dos arquivos dedicados e dos blocos inline, nomes qualificados, filtros, dados, versões, regimes e resultados esperados. Uma renomeação de fachada mantém o módulo lógico e o bloco sem edição. Revalidar caminhos relativos. Se a mudança exigir alterar uma expectativa ou fixture, interromper esse corte e revisar o desenho. Usar **outro** alvo e manifesto para provas novas. Nenhum caso histórico é o Red de um contrato novo.
- Antes de cada execução autorizada, verificar espaço para compilação, dados e logs, pré-requisitos da ferramenta, disponibilidade do insumo e isolamento. Usar HOME privado, artefatos próprios, diretórios de prova em target conforme RULES, sem mover instalações pessoais. Preservar logs, hashes e códigos brutos com `evidence-run` fora do RTK. Para execuções diferenciais aplicar retenção conjunta de dez lotes e dez avulsas, com insumos em essentials.

## Red, Green e Refactor por comportamento

Em 242–253 cada nova prova recebe ID permanente e uma linha em `tests/reconstrucao/cases.tsv`. Associar família de operação abaixo, contrato, origem e destino, tarefa, fixture com hash, pré-condições, assinatura de instrumento, alvo e nome completo, perfil, SO, arquitetura, versão Rust e SDK, limites, comando, esperado, observado, stdout, stderr, status e revisão de **cada** etapa. Acrescentar os IDs AND do [Android](plano_android.md), os casos do [Core](plano_core.md), os controles [do host](plano_host.md), P244, P245 e P255 do [perfil](plano_perfil.md) e cada grupo T/E consolidado. Criar sufixos por variante, consumidor e controle negativo.

1. Especificar a transição ou saída pública e a invariável de posse, isolamento ou custo sem copiar o algoritmo. Escrever a prova mínima e rodá-la sozinha. Red exige falha **pela causa prevista**. Se já passar, preservar como controle de caracterização e encontrar o requisito ainda descoberto. Um erro de ambiente, caso ausente ou falha de compilação genérica não vale. Para contrato estático negativo registrar a regra ou diagnóstico específico.
2. Fazer a menor alteração coerente para cumprir o contrato, repetir a prova isolada com a mesma entrada e documentar Green. Refatorar o conjunto de consumidores, remover alternativa anterior e repetir apenas as provas novas afetadas. Se uma propriedade mudar, outro Red. O saldo de recursos deve incluir a via de erro.
3. Exemplo futuro para alvo novo usando o [filtro do Cargo](https://doc.rust-lang.org/cargo/commands/cargo-test.html). Fixar `[[test]]` com `test = false` para execução explícita, como nos alvos manuais do projeto. Não registrar benchmarks ou diferenciais automáticos no caminho convencional. Para unitário junto ao módulo usar `--lib` ou o binário específico, sempre com nome novo completo. Conferir exatamente um caso executado, zero ignorados e motivo do resultado, inclusive logs. Código de saída sozinho é insuficiente.

```sh
evidence-run cargo test --locked --test reconstrucao ciclo_sessao::close_com_fila_cheia -- --exact --nocapture
```

A linha é uma especificação de alvo a criar. Manter uma lista positiva distinta por alvo para que `cargo test`, `correctness.py`, scripts agregadores, CI e comandos que incluem M00 não sejam usados durante a implementação. Nas provas com efeitos de host lançar somente o filho isolado do caso indicado. Compilação rápida pode orientar a migração. A coleta experimental de desempenho, o estresse e a execução completa ficam para o lote.

## Matriz por operação da AET-169

Cada linha é uma família de provas próprias, com comparação posterior ao legado do mesmo contrato. A [classificação da operação](fluxos_android.md) detalha o que pode sair. O [fluxo do Core](fluxos_core.md) e os [controles de segurança](invariantes.md) fixam os donos. Contar custo por tentativa, geração, bytes e consumidor efetivo. Preservar todas as recusas de admissão. Para semântica Android, preparar um caso diferencial novo em manifesto separado e registrar tag, imagem, fixture, mesma entrada e normalização permitida. Fonte AOSP lida não conta como execução.

| ID e tarefa | Operação e fixture própria | Resultado e contraprova de admissão ou recuperação | Custo e regressão independente |
|---|---|---|---|
| O01 · 245,252 | CLI, argv tradicional e natural | Mesma intenção e status. Ambiguidade, combinação proibida ou segredo de ensaio sem efeito | Contar parsers, I/O e processos. Repetir comandos e completion |
| O02 · 247 | Finder APK, conjunto local | Prévia idêntica ao CLI. Cancelar antes de publicar ou trocar o APK | Leituras e bytes. Instalador em HOME privado |
| O03 · 247 | Instalar base assinada | Confirmar geração integral. Falhar antes de obter staging e preservar sentinela | Hash por fronteira. Conferir recibo e reinstalação |
| O04 · 247 | Splits em ordens distintas | Conferir cada parte. Recusar falta, duplicação ou assinatura incoerente | Contar parses por parte e bytes. Abrir recurso em split |
| O05 · 247 | Atualização solicitada | Continuidade e estado anterior em recusa ou falha parcial | Publicações e I/O. Reiniciar após falha |
| O06 · 247,249 | Atualização pelo app | Posse até commit. Trocar UID, escolha ou geração | Verificações de posse e Binder. Confrontar PackageInstaller |
| O07 · 247 | Remover com sessão viva | Respeitar exclusão. Reserva estranha e link não eliminam dados | Aberturas e saldos de volume. Conferir remoção e retorno |
| O08 · 247 | Finder .aet movido | Seleção válida sob guarda. Recibo obsoleto invalida | Uma seleção elegível. Reabrir por caminho e identidade |
| O09 · 245,248 | Launcher concorrente | Handshake compatível. Uma reserva consumida, versão errada recusada | Processos e tempo até janela. Comparar com CLI |
| O10 · 245,246 | Settings com estado ausente ou truncado | Mesma decisão do Core. Configuração inválida sem promoção de capacidade | Bytes e leituras. Paridade GUI e headless |
| O11 · 246–248 | QuickCore e pacote estável | Regime autorizado por operação. Troca de geração obriga nova decisão | Seleções, digest e partida. Comparar abertura fria e aquecida |
| O12 · 248,249 | Domínio direto com função declarada | Publicação e primeira resposta distintas. Recusar função não oferecida | Processos e ativações. Comparar identidade e resultado |
| O13 · 248,249 | SystemServer e Hybrid | Manter barreiras, observadores e escritor correto. Rejeitar prontidão prematura | Custo por serviço e travessias. Conferir persistência após retirada |
| O14 · 243,248 | Worker e ART, ELF próprio | Entrada autorizada e término esperado. Recusar perfil, página ou import incompatível | Mapas, CPU, falhas e término. Comparar ART e runner |
| O15 · 243,251 | Bibliotecas e memória | Mesma imagem, símbolos e permissões. Negar troca e W+X | Relocações e bytes. Conferir TLS, retorno e retirada |
| O16 · 249 | Binder local, Parcel válido e curto | Status e FD corretos. Reentrada, opcode desconhecido e geração revogada | Latência, cópias e FDs. Comparar referência Android |
| O17 · 249 | Serviços e concessões | Prontidão e efeito com autoridade. Revogar durante chamada | Ativações por interesse. Verificar identidade e ordem de callback |
| O18 · 248,251 | Multiprocesso e monitor | Esperar cada filho uma vez. Falha de spawn, evento tardio e SIG fatal | Threads, filhos e FDs residuais. Confirmar logs em todos os processos |
| O19 · 250 | Renderização, Counter e entrada | Primeiro frame visível, foco correto. Fence tardia e slot vencido | Bytes, frame, picos, descartes. Confrontar cena e headless |
| O20 · 248,250 | Pausa e retomada | Identidade e foco válidos. Recusar evento anterior à pausa quando revogado | CPU e memória em repouso, reativações. Reabrir sem duplicar processo |
| O21 · 247,251 | Recuperação após queda | Último estado confirmado. Interromper cada fase e conferir máscara, locks e volumes | Tempo de recuperação e saldo por volta. Repetir partida e escrita |
| O22 · 248,251 | Encerramento com canal cheio | Close confirmado ou falha explícita. EOF, sinal parcial e saída durante stat | Prazo, wake, joins, locks e zero recursos residuais. Verificar quiescência |

Cruzar os controles K e L da [decomposição 169](../../roadmap/decomposicao-169.md) com cada operação aplicável. M07 conserva instalação, partida, janela, identidade, confinamento e retirada. De M08 a M16 repetir, no marco titular, os recortes de áudio, documentos, edição, rede, apresentação de vídeo, sensores, mapas, trabalho em segundo plano e web. Essa rastreabilidade não adianta uma capacidade futura nem posterga a preservação do que já funciona.

## Baterias e critério de parada

1. Só após fechar a implementação conjunta e os controles, AET-254 percorre todos os novos casos de unidade e integração, depois os arquiteturais, contratos e concorrência, segurança e isolamento. Incluir limites, propriedades com sementes, mutações dirigidas dos verificadores, estresse e recuperação. Mutações sobre cópia descartável. Distinguir mutante morto, sobrevivente, equivalente e inconclusivo. Um sobrevivente que altera contrato exige novo Red.
2. AET-255 mede os [14 orçamentos](plano_perfil.md) no M3 com controles pareados e custo da coleta. Usar amostras idênticas por revisão, sem cruzar regimes. Publicar distribuições, CPU, RSS e memória compartilhada, picos, I/O, estabilidade, chamadas e contagem de processos. Preservar todos os casos independentes após falhas. Encerrar o lote antes de corrigir. Agrupar por causa, componente e contrato. Repetir afetados, dependentes bloqueados e controles negativos. Só submeter a suíte nova para aprovação após reconciliar planejados e executados, logs e perdas.
3. **Após aprovação da suíte nova**, AET-256 faz a prova legada independente por alvo e nome congelados, depois diferenciais Android, aplicativos reais e os 14 Perfect históricos por versão, ambiente, fluxo completo e selo. Não executar um agregador que incorpore regressão integral ou M00 sem a autorização correspondente. Falha legada requer classificar regressão, contrato, acoplamento, defeito anterior, divergência de referência ou instrumento. Não editar automaticamente o caso. Aplicar ADR 084 em todos os estágios. Não contar ausências, ignorados, incompatíveis ou bloqueados como êxito.
4. **Após autorização específica**, executar regressão integrada e [M00](../../engineering/baseline-m00.md) nos estágios correspondentes, incluindo `tests/verify.sh --android` quando coberto por ambas as autorizações. Conferir fixture e toolchain atuais, 13 linhas de comportamento, seis identidades, saída 2, rejeição 3, SIGTRAP controlado 5, retornos 42 e 7, permissões e retirada. Registrar separadamente qualquer caso sem insumo e o efeito sobre o aceite. Não fechar com lacuna indevida.
5. Consolidar o quadro antes/depois do [diagnóstico](diagnostico.md) com o mesmo método por população, revisão, denominador e link bruto. Registrar também contratos sem dono, código morto comprovado, violações abertas, substituição dos consumidores e custo medido. Nenhuma declaração de vitória com base em número de arquivos ou linhas.

## Reversão por unidade de posse

Cada tarefa técnica lista risco R242–R253 e contraprova. Marcar a revisão anterior à troca, documentar dependentes e manter uma só autoridade gravando. Em falha, interromper novas admissões no caminho afetado, preservar logs e estado, revogar ativações, drenar chamadores, recolher filhos e liberar recursos próprios antes de restaurar a unidade anterior. Reverter os commits da campanha em ordem inversa das dependências em branch, sem reset destrutivo, sobrescrita de alterações do usuário ou reescrita da história publicada. Não apagar dados desconhecidos, reinstalar por cima de dados pessoais ou reutilizar processos com restauração incerta.

Para publicação persistente, conservar a geração íntegra anterior até a confirmação, verificar identidade e formato na recuperação e impedir reabertura com um leitor incompatível. Para protocolo, restaurar ambos os extremos. Para perfil, cancelar reservas, preservar os arquivos parciais com indicação de perda e restaurar os leitores. Para medição inválida ou classificação incorreta, R254–R256 preservam a primeira evidência e repetem só o recorte autorizado. Validar a reversão com a mesma prova focal e o respectivo controle. Uma prova de falha exige um registro novo, nunca a supressão do anterior.

28/12/2026 · [AET-165 · inspeção real de Gates](gates.md) integra esta campanha. Incluir R165-01 a R165-09 na validação da instrumentação, do dono e do QGK Inspector.
