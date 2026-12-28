# Regras, vitrine e proveniência

[Seis documentos](raiz.tsv) na base, incluindo MARCOS.md com modificações locais preexistentes. Investigação sobre aa6dfe92. Nenhum gerador publicado ou material de atribuição alterado.

## Três populações de tarefas

A [vitrine](../../../README.md#task-progress) tem 202 IDs distintos. São 104 concluídos, 29 em progresso, 5 em investigação, 27 planejados, 30 condicionais e 7 adiados, coerentes com o total publicado. O [quadro](../../../tasks/README.md) tem 237 linhas numeradas distintas. As 35 ausências no bloco público são 205, 206 e 208–240. A AET-207 já está incluída. A nota desta investigação fica fora das duas tabelas. O [gerado local](../../../MARCOS.md) tem 156 linhas numeradas em 18 marcos, incluindo 19 no M07.5. O gerador seleciona tarefas do roadmap. As três percentagens não podem usar um único denominador.

A conferência dos alvos relativos encontrou doze referências a arquivos ausentes no documento gerado, incluindo links que saem da pasta tasks sem correção de base. Para contar foram retirados fragmentos, links externos e âncoras internas. Não trocar a versão local pelo resultado de uma regeneração. Cruzar com [a análise do gerador](tarefas_d.md) antes de decidir como preservar o estado local e separar barra literal de coluna. O [guia de contribuição](../../../CONTRIBUTING.md) aponta à vitrine e à automação, separa emulador e ELF local e exige identificação da revisão. Sua sugestão de testes gerais não autoriza a validação antecipada desta campanha.

## O que a superfície pública promete

A versão 0.23.71+229 confere com o manifesto de raiz. O uso de SystemServer por padrão, a existência de Hybrid e a seleção explícita de QuickCore devem ser cobertos mesmo que o fluxo de launchers escolha um regime diretamente. A evidência de 14 Perfect continua histórica. O número de 8,56 s para Counter e as medianas de quatro apps sob pressão na build 116 não compartilham condições. Os objetivos publicados de 500 e 100 ms para Counter seguem distintos das metas iniciais de 1 s e 300 ms para app simples. Uma não relaxa a outra. O benchmark de abertura termina na apresentação e a amostragem da árvore a cada 100 ms pode perder picos. A comparação de regimes depende de usuário, volume, temperatura, pressão e ativação de logs.

A descrição do QuickCore como composição mínima sem capacidades precisa ser confrontada com as [autoridades](governo.md), o [ciclo do processo](encerramento.md) e o armazenamento. A sequência de dois consumidores é uma exigência a demonstrar por contrato. O exemplo de dono único com release não prova a retirada independente nem a política de residência. A advertência sobre APKs não confiáveis e AET-062 tem precedência ao interpretar os exemplos da CLI e o resumo da segurança.

## Restrições de mudança

[AGENTS](../../../AGENTS.md) fixa a fase e a branch. O rodapé que ainda aponta M07 como atual conflita com o quadro e a instrução explícita de suspensão em marco/m07.5. [RULES](../../../RULES.md#direção-das-dependências) separa seis grupos conceituais no Core. Em particular, services não tem permissão geral de importar app, domínio, plataformas ou subsistemas. Configuração requer separar a leitura por adaptador e a resolução de valores. Contrato comum pode depender de foundation e constants, preservando tradução do erro e recursos do hospedeiro com os donos. O texto sobre Admin, Studio e dashboard não esgota o Settings, cuja equivalência precisa ser aferida por operação. As exceções de símbolos de ponte não autorizam dependência Rust em sentido inverso.

## Cobertura das notas

A tabela Rust de [avisos de terceiros](../../../THIRD_PARTY_NOTICES.md#rust-dependencies) tem doze pares nome e versão para 23 externos no Cargo.lock principal. Os dezesseis blocos de texto foram cotejados com as licenças dos arquivos locais após conferir o digest do arquivo contra o lock. Todos coincidem com espaços periféricos removidos. Das onze entradas fora da tabela, sete são citadas no parágrafo de Settings e também estão no lock desse crate (block2, dispatch2, objc2, objc2-app-kit, objc2-core-foundation, objc2-encode e objc2-foundation). bitflags aparece no lock de Settings. As três restantes são objc2-io-surface, objc2-metal e objc2-quartz-core. As features zephyr-core e rust-window devem ser discriminadas. Presença em lock não prova vínculo no binário. Validar por produto, feature, alvo e bundle antes da distribuição, junto das referências a assets e dos notices dos insumos originais. Este levantamento é de inventário.

Evidência local 152943.WmyMEwYt em 28/12/2026. Reproduzir com linhas de tabela iniciadas pelo link AET, IDs únicos e último campo de situação na vitrine. Comparar os blocos text com os arquivos de mesmo nome da versão no cabeçalho no pacote Cargo identificado pelo lock.
