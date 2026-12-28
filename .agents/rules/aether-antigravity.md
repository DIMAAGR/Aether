---
description: Regras permanentes do Antigravity para o Aether (Context Mode, RTK, evidence-run, GitNexus, versionamento ADR 078 e continuidade).
---

# Regras permanentes do Antigravity — Aether

Estas regras complementam o `AGENTS.md` do repositório (preservando-o integralmente) e valem para o agente principal e todos os subagentes, inclusive após compactação, reinicialização ou troca de modelo.

## 1. Context Mode MCP e RTK

- Reutilize as instalações locais em `~/.local/share/aether-context-tools/bin/` (`context-mcp`, `context-mode`, `aether-context`, `rtk`, `daily`, `evidence-run`).
- Servidor MCP local stdio configurado em `~/.gemini/config/mcp_config.json` como `context-mode` apontando para `/Users/italomatos/.local/share/aether-context-tools/bin/context-mcp` com `args: ["--agent", "antigravity", "--workspace-folder", "/Users/italomatos/developer/miscelaneous/aether"]` (via registro reversível `tools/context/antigravity_agent.py` na versão 2.2.7; nunca falsificar a identidade usando `--agent gemini`, `vscode` ou `claude-code`).
- Hooks nativos do Antigravity ativos em `.agents/hooks.json` (`SessionStart` para status do índice e lembrete de fluxo; `PreToolUse` em `run_command` para encaminhar leituras simples `git status`/`diff`/`log`/`ls` ao `rtk` sem interferir em `evidence-run` nem em pipelines complexos).
- Não duplique instalações, não substitua versões funcionais nem altere configurações do Claude Code ou Codex.
- Ao iniciar ou retomar uma sessão: use `ctx_resume` quando disponível, execute `aether-context status` e `aether-context sync` na árvore ativa, confira revisão Git e alterações locais.
- Use `ctx_search` (ou `aether-context search`) antes de leituras diretas, `grep`, `rg`, `cat` ou `sed`. Use `ctx_execute` e `ctx_batch` para processar logs, JSON, XML, diffs, benchmarks e saídas extensas. Consulte arquivos originais diretamente para edições precisas, exatidão ou lacunas do índice.
- Sincronize novamente após mudanças relevantes e antes de confiar em alterações paralelas.
- Use `rtk` em todos os comandos compatíveis (`rtk git status`, `rtk git diff`, `rtk git log`, `rtk ls`) e `daily` para resumos operacionais. Nunca envie saídas comprimidas do RTK ao Context Mode.
- Use `evidence-run` para builds, testes, benchmarks, auditorias, CI e medições de desempenho, preservando stdout, stderr, código de saída, argumentos, ambiente, diretório, permissões e umask.
- Atenção a `evidence-run-umask.md`: enquanto o wrapper propagar `umask 077`, capture a máscara do chamador antes e restaure-a apenas no subprocesso do comando sensível (ex.: builds de fixtures/APK e M00), registrando a intervenção junto à evidência.
- Nunca indexe credenciais, tokens, senhas ou dados privados.

## 2. GitNexus (obrigatório quando aplicável, local e isolado)

- Instalado localmente em `~/.local/share/aether-context-tools/runtime/gitnexus` (570 MB, sem pacotes de embeddings) com wrapper `~/.local/share/aether-context-tools/bin/gitnexus` e prebuilt `@ladybugdb/core-darwin-arm64@0.18.3`.
- Registrado no Antigravity em `~/.gemini/config/mcp_config.json` como `gitnexus` (`args: ["mcp"]`), sem alterar configurações do Claude Code ou Codex.
- Índice local `.gitnexus/` (250 MB) ignorado localmente via `.git/info/exclude` e filtrado por `.gitnexusignore`.
- Fluxo obrigatório quando aplicável:
  1. Context Mode (`ctx_search` / `aether-context`) para documentação, decisões e histórico.
  2. GitNexus (`context`, `query`, `cypher`, `trace`) para símbolos, chamadas e dependências.
  3. `impact` antes de alterações estruturais.
  4. Implementar a alteração.
  5. `detect_changes` após implementar para revisar o impacto do diff.
  6. `evidence-run` para validações reais.
  7. Atualizar os índices (`aether-context sync` e `gitnexus analyze --index-only`) e a documentação.
- Nunca trate o grafo estático como completo (medido: `impact("frame_extent")` retornou 0 callers embora `relayout` chame a função, e Swift recusou 15/16 fallbacks; FTS/BM25 indisponível no CDN LadybugDB v0.18.1): confirme relações JNI, Binder, reflexão, carregamento dinâmico e chamadas entre linguagens com código-fonte, instrumentação e testes reais.
- `daily` e `rtk` são obrigatórios nos comandos operacionais compatíveis. `evidence-run` é obrigatório em builds, testes, benchmarks e auditorias (preservando `umask` do chamador).

## 3. Versionamento obrigatório (ADR 078)

- Formato oficial: `MAJOR.MINOR.PATCH+BUILD`.
- `BUILD`: global, crescente, nunca reiniciado. Incremente uma vez por entrega executável distinta disponibilizada para uso ou validação compartilhada. Não incremente por recompilação simples, tentativa de build, mudança só documental, teste isolado ou contagem de commits.
- `PATCH`: correções compatíveis sem nova capacidade pública (ex.: `0.16.0+129 → 0.16.1+130`).
- `MINOR`: nova capacidade pública ou consolidação de marco, zerando `PATCH` (ex.: `0.16.1+130 → 0.17.0+131`).
- `MAJOR`: reservado à `1.0.0` (primeiro contrato público estável), somente com aprovação.
- Antes de cada nova entrega executável: confira manifestos (`Cargo.toml` e `Cargo.lock` e demais referências aplicáveis), reserve o número sem conflito, atualize `README.md` quando aplicável, compile e valide com a nova versão, confirme versão na CLI e UI/dashboard aplicável, registre em `docs/progress/engineering-log.md` e na tarefa AET, e inclua no commit da entrega.
- Não crie tags, releases públicas nem publique DMGs sem autorização do mantenedor.

## 4. Continuidade, evidência e comunicação

- Após cada entrega relevante, atualize `docs/progress/engineering-log.md`, tarefas AET, quadro de progresso (`tasks/README.md`), matriz de compatibilidade, roadmap/ADRs/docs arquiteturais quando aplicável e sincronize o Context Mode.
- Preserve sandbox/isolamento dos apps, não crie hacks por nome de pacote, não enfraqueça certificados ou permissões, respeite o limite de 8 GB de RAM.
- Comunique-se em português brasileiro, reportando: versão/build atual, tarefa AET, problema, implementação, resultados de testes, regressões e próxima etapa.
