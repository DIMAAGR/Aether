# AET-186 — Separar os insumos essenciais dos resultados de teste

**Estado** · Concluída em 23/12/2026 · M07. Pedido do mantenedor em 22/12/2026.

**Relacionadas** · [Organização de target/differential](../RULES.md#organização-de-targetdifferential), [AET-149](149-confinamento-hospedado.md), [AET-163](163-contrato-instalacoes.md).

## Necessidade

`target/differential` misturava resultado descartável com insumo que o build e a execução exigem. Limpar era arriscado, e `cargo clean` apagava apps instalados e referências que não se recriam sozinhas. As sessões avulsas chegaram a 731, contra o limite de dez.

## Decisão

- Insumos ficam em `essentials/`, na raiz e fora do Git. O [README da pasta](../essentials/README.md) diz o que é cada uma e o nome antigo. Alternativa recusada: `target/essentials`, que `cargo clean` alcança.
- `target/differential` guarda só resultado. Limite de dez lotes e de dez sessões avulsas, citadas ou não.
- Todo lote com data no nome entra na contagem, em qualquer grupo. Antes, a marca `.keep` e os nomes escritos à mão escapavam, e havia 201 lotes.
- Os scripts em `tasks/evidencias/` continuam com os caminhos da época. Para repetir um deles, usar o mapa do README.
- `link-window-manager.py` e `build-classloader.sh` leem um pacote que guarda os nomes antigos por dentro, e por isso ainda os citam.

## Isolamento

O perfil dos workers lia `target` inteiro e negava `installed-*` e `external`. Agora lê também `essentials` e nega `essentials/apps`. A regra das sessões e dos lotes não mudou. No sandbox do macOS, `confined_artd_denies_private_data_and_writes` lê um insumo e recebe `EPERM` ao gravar nele e ao ler um app instalado. O teste `grants_deny_other_environments_and_write_only_app_data` confere a ordem das regras.

## Limpeza autorizada

Depois da validação sai o que não é insumo nem lote: volumes das séries `aet169-*`, `m05-close-*`, `m05-interrupt-*`, `m06-*` e `recovery-*`, instalações descartáveis `installed-org.example.aet062.*`, sondas e logs soltos. As evidências escritas nas tarefas ficam, sem a pasta original.

## Critérios de conclusão

- [x] Suíte, Clippy e `cargo fmt` limpos com os insumos só no lugar novo. 1169 testes, 0 falhas, 18 ignorados (run-20261222-161315.WuLdkTnK)
- [x] Launchers instalados antes da mudança voltam a abrir, com a CLI de `target/release` recompilada por autorização do mantenedor. Calculator e Notes abrem pelo ícone. O Music (`com.ishacker.android.music`) é recusado pelo `targetSdkVersion`, regra que o build 107 já tinha
- [x] Build da CLI e sessão real abrem app com os caminhos novos. Campanha System UI 4 de 4 (`suites/aet142/20261222-190725-f00a4d75bb`)
- [x] Bibliotecas de integração do Android recompilam a partir de `essentials/`. As seis saem idênticas byte a byte
- [x] App com dados do laboratório reabre depois da mudança. Counter, código 0
- [x] `target/differential` só com dez lotes e dez sessões. O disco livre foi de 7,2 para 12 GB
