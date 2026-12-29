# AET-242 · Relatório de arquitetura manual

Plano anterior ao Red em 3d393b00. O [analisador](../../../tools/architecture/README.md) oferece modos distintos. main.rs:115–147 seleciona as features explicitamente e retorna falha em achados. review.py:154–191 distingue lacuna de decisão, digest vencido e mudança de posição, mas o código de saída admite corpos pendentes para permitir revisão local. migration.py admite exclusões identificadas e devolve 1 enquanto faltarem destinos. inventory.py check preserva a referência física do legado. A coordenação deve tratar essas diferenças sem mudar os contratos locais.

* R242-CI1. Derivar fecho das features locais do manifesto Cargo. Separar default e ausência de defaults, cada raiz e seu par com telemetry. Ignorar arestas de dependências externas, não ignorar raiz desconhecida. Reutilizar o resultado de conjuntos idênticos. Não supor compilabilidade de toda combinação.
* CI2. Dublês de análise e relatórios privados temporários. Um método sem revisão bloqueia a etapa mesmo se o processo retornou 0. Uma falha de inventário impede usar seu arquivo parcial, sem impedir os outros escopos. Preservar bytes, status, diretório de origem e motivos de bloqueio de cada comando. Incluir exit não zero de migração e relatório de feature. Não rodar o analisador integral.
* CI3. Workflow somente manual para a etapa de validação, referência fixa de ferramenta, checkout sem credencial persistente, sem escrita no repositório, encerramento sem encobrir falhas e recibos privados no espaço de artefatos da execução. Sem push automático, testes históricos, build do produto ou publicação de release. Recusar troca da referência congelada antes de conferir seus hashes. Não iniciar workflow neste lote.
* CI4. Falha de compilação da ferramenta deixa o inventário histórico e migração independentes. Zero invocações da ferramenta indisponível ou de recibos antigos. Não reutilizar diretório de relatório.

Reversão retirando apenas o disparador manual e o coordenador. Sem mudança de runtime ou Settings. Consultadas as orientações de [sintaxe de workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax) e [fixação de ações](https://docs.github.com/en/actions/reference/security/secure-use). Usar os hashes já adotados pelo workflow roadmap. O disparo manual depende de o arquivo chegar à branch padrão após aprovação do marco.
CI5. Uma saída TSV truncada pode preservar a coluna de decisão sem identificar o método. Recusar cabeçalho incompleto, campos ausentes e evidência indicada por traço. Preservar o comando local de revisão. Emitir contexto de versão, plataforma e revisão junto ao relatório da automação.
## Resultados focais

Em 29/12/2026, prefixo local `run-20261229-`. A falta do módulo motivou os quatro primeiros Reds. O quinto isolou uma aceitação indevida de saída parcial após a inclusão de um cabeçalho correto.

| Caso | Red | Green | Após extrair QUEUE_HEADER de review |
|---|---|---|---|
| R242-CI1 | 032737.dvjqXiNP | 032820.txMtmKOm | 032917.AlRgy11Z |
| R242-CI2 | 032737.RYxUfFHq | 032821.3HIPci1g | 032918.cI7HvgF8 |
| R242-CI3 | 032737.CErLocUY | 032821.gs6uXUkt | 032918.KRZnDpPJ |
| R242-CI4 | 032737.5fm1lbmj | 032821.y5Dioj9g | 032918.E3xjInc5 |
| R242-CI5 | 032845.KGvgmclw | 032905.dF5N8UVV | 032918.P2LIRVKT |

Contratos Q1–6 do leitor após compartilhar o esquema, na ordem, 032918.t9FoTUIV, 032918.QlYKUg0B, 032918.xyusR93K, 032918.XpMkkvWo, 032919.raplXeMe e 032919.QvAhZYf4. Um seletor por recibo. O controle do workflow inclui leitura YAML via Psych. Os demais usam dados sintéticos e executores injetados. A matriz real e o runner de CI continuam reservados à validação. A conferência de digest externo à ferramenta ocorre no workflow. No uso local a origem de confiança continua sendo a revisão conferida.
