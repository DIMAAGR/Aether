# Continuidade do Pós-M06

Ao retomar, consultar [quadro](../../tasks/README.md), [dependências e saída](consolidacao-pos-m06.md), AGENTS.md e o estado local do Git. Última revisão em 16/12/2026, Mac ARM64, Android 15, 8 GB. Campanha aberta. M07 bloqueado.

## Ponto de retomada

**Fase 1, investigação transversal.** O último lote já estava em validação seletiva ao chegar a instrução permanente. Não iniciar novas implementações até concluir o levantamento e planejar o conjunto. A próxima passagem deve cobrir abertura e autorização, recursos compartilháveis, memória e transporte gráfico em conjunto. Conservar a CLI e o caminho headless. Não pressupor daemon, UID comum ou confiança entre ambientes.

- Concluído com evidência histórica, AET-133. Manter [auditoria](counter_execution_audit.html) e o painel original. AET-030/031 e M06 não foram reabertos.
- Em andamento, AET-043/116/119/125/130/132 e os recortes de 134–143 descritos no quadro. Ainda falta fechar o grafo das dependências obrigatórias, retirar o ART auxiliar, separar a disponibilidade legítima de CE da prontidão global, comprovar WAL e Keystore e comparar as alternativas de apresentação e compartilhamento.
- A [série do Counter](../../tasks/137-gestos.md) separa janelas estabilizadas dos primeiros cliques. 89–114 ms com espera anterior não demonstram redução do custo do listener. A [reanálise e validação ao vivo](../../tasks/142-janelas.md) preserva a primeira recusa de resize, confirmação por geração e correção de foco.
- Controles completos anteriores à última alteração de descritores e JNI, M05 com M00 [42/42](../../tasks/evidencias/142/m05-c2a4d72a18.jsonl), M06 [44/44](../../tasks/evidencias/142/m06-fee3d7114d.jsonl). A bateria [2d86c3908b](../../tasks/evidencias/135/slice-2d86c3908b.jsonl) é seletiva, 361 Rust aprovados e 2 ignorados, foco, buffers, build e Counter público aprovados. Não extrapolar aos demais APKs.
- O histórico de mudanças inclui 46b78e8 (ANGLE), 5743342 (classificação de texto), 70dcfd4 (APEX), b7f888a (oráculo de recuperação), fce59c5 e 242072b (resize), 54b682c (foco da automação), 76f4b8b (replay). Preservar edições locais do autor no README, AET-132, materiais de pesquisa e site.

## Descobertas que determinam os próximos passos

1. Rastrear o chamador dos dois [pedidos ao Gatekeeper](../../tasks/evidencias/135/interest-2d86c3908b.log) pelo SystemServer. Há procura com códigos 2 e 1. Uma oferta sem despacho não permite retirar descoberta, morte nem autorização. Verificar a diferença entre transação enfileirada, resposta e uso. Cruzar com LockSettings, IVold e Keystore.
2. Seguir prepare_installer e complete_installer até onIdle e o despacho real em InstallActivityProbe. O shell conserva UID 2000, verifica PM e AMS novamente e exige autorização do Core. O cliente visual deixou de carregar a fila JNI. ART e a transição checkFinishBootingLocked permanecem. Separar os efeitos da fase 600 de diagnóstico, identidade e disponibilidade. Não pular controles de firewall para ganhar tempo.
3. Cruzar os PIDs dos pares v6-same e v6-distinct com o inventário público. Atribuir páginas por objeto e geração, incluindo compressão e swap. Não tratar RSS somado como memória exclusiva. Diferenciar workers do laboratório e da CLI.
4. Seguir o RGBX desde a fila Rust até Metal. A fila e o cache compartilham uma única referência de arquivo por alocação. O envio de direito, novo mapa no apresentador e shader ainda existem. A alternativa IOSurface e o compartilhamento entre aplicativos continuam hipóteses.
5. Registrar fontes, lacunas e matriz no quadro antes de passar à fase 3. Reproduzir primeiro com dados arquivados. Não iniciar regressões para cada frente.

## Reprodução

Executar da raiz conforme as fases e o roteamento de evidências. Os diretórios locais das suítes estão sujeitos à retenção. Usar os resumos versionados quando os traços brutos expirarem.

```sh
python3 tests/differential/visual_replay.py --only layout
python3 tests/differential/visual_replay.py --jobs 2
sh tests/fixtures/framework-probe/build-direct.sh visual
./target/release/aether test m06 --only v6-buffer --only v6-focus --only v6-public
./target/release/aether test m06
./target/release/aether test
```

Os dois últimos comandos são de consolidação, em sequência. O último inclui M00. Para reconstituir o lote 2d86c3908b usar target/differential/suites/m06/20261217-003100-2d86c3908b e o registro local de evidence-run 20261216-213059.7HzLfFhG. Nenhum trabalho em segundo plano é necessário à retomada.
