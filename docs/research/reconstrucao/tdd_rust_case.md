# AET-242 · Vínculo individual de artefatos Rust

Plano do item 3 de [prontidão](prontidao_suite_ea1c.md#corte-mínimo-ainda-necessário-para-executar-por-id) antes da AET-254. Só arquivos Python gerados em TemporaryDirectory privado, com nomes e saídas inventados. Nenhum build, chamada ao Cargo, compilador, catálogo libtest real ou suíte. Reaproveitar focused._cases, focused.integration_catalog, focused.passed e o ciclo de espera de PYA. Não executar comando recebido em recibo. A única execução possível é do artefato aprovado com nome registrado fixo e opções constantes.

* RSA1, identidade. Vincular manifesto, snapshot, perfil, configuração, SHA-256 e localização de artefato. Para test:reconstrucao exigir a CLI incorporada com identidade própria. Impedir alterações antes e durante o teste.
* RSA2, catálogo. Validar recibos de listagem total e ignorados do mesmo digest. Em alvo misto exigir bijeção dos nomes solicitados, sem selecionar os demais. Em integração exigir catálogo fechado. Recusar ambiguidades, nomes ausentes, ignorados ou formato inválido.
* RSA3, seleção. Despachar somente ID do grupo exato com --exact e --nocapture. Preservar bytes, resultado e identidade. Recusar filtros, outro alvo ou features e ID ausente antes de iniciar.
* RSA4, resultado. Exigir retorno zero, sumário e linha de sucesso exata, sem fatal ou segunda linha de resultado. Incluir falha, retorno não zero com saída plausível, ausência, sinal, excesso de bytes e timeout. Sinalizar apenas grupo novo ainda não coletado.

## API de vínculo

O coordenador deverá escolher cada grupo Rust explicitado pelo [planejamento estático](tdd_reconstruction_plan.md) e obter recibos de uma única compilação por configuração autorizada. O [adaptador](../../../tools/architecture/rust_case.py) não chama Cargo e não produz listagens. `RustCases(root, snapshot_sha256=..., profile=..., build=..., listing=..., ignored=...)` recebe o checkout, o digest da projeção e o perfil esperados de forma independente. O dicionário build deve fornecer returncode zero, profile, snapshot_sha256, manifest_sha256 de cases.tsv, target, features no formato do manifesto, artifact e cli. Cada executável está representado pelo par de caminho relativo e SHA-256. A CLI deve ser nula fora do alvo test:reconstrucao e distinta do executável de prova nesse alvo. Exigir a identidade da CLI pelo vínculo em tempo de compilação de [main.rs](../../../tests/reconstrucao/main.rs#L30).

Os caminhos de build aceitos ficam em target/, tools/architecture/target/ ou interfaces/admin/target/, sem links nem caminhos externos. O coordenador ainda deve confirmar independentemente que o recibo de build é autêntico e que o artefato corresponde aos metadados de Cargo, ferramentas, arquitetura, configuração, flags, CLI incorporada e entradas aprovadas. A presença de um hash fornecido pelo próprio chamador não constitui essa autorização.

Cada observação de catálogo é um par de digest do executável e CompletedProcess com argv de listagem, stdout bruto, stderr vazio e retorno zero. O adaptador só confere esses dados. Aceita caminho absoluto verificado seguido de `--list --format terse` ou `--ignored --list --format terse`, nessa ordem. Rejeita entradas sem LF, duplicatas, ignorados fora do catálogo, ausência e benchmark no lugar de teste. focused._cases restringe os seletores do grupo pelo alvo e conjunto de features. Em alvo misto um nome alheio listado não é selecionável. No alvo de integração focused.integration_catalog ainda exige o multiconjunto completo e nenhum ignorado.

## Contrato de execução posterior

A chamada `run(case_id, directory, timeout=..., max_output_bytes=...)` exige diretório privado novo, prazo finito positivo em segundos e limite positivo inteiro de bytes combinados para o oráculo. O comando só contém o executável aprovado, o nome registrado exato, --exact e --nocapture. A ausência de ID no grupo é erro antes de criar a tentativa. Os hashes de manifesto, binário e CLI aplicável são verificados no vínculo e antes e depois de cada execução, com custo linear nos bytes. Evitar rehash exigiria uma prova de imutabilidade posterior. A leitura em blocos limita o custo transitório por arquivo. O controle não elimina uma corrida com troca e restauração entre as verificações. O coordenador deve reservar artefatos estáveis e impedir reconstruções concorrentes.

Sessão POSIX separada e espera por [python_case._wait](../../../tools/architecture/python_case.py). stdout.log e stderr.log permanecem brutos inclusive se excederem o limite. result.json inclui status, código real, PID, tempo do processo, estabilidade, excesso no momento da observação, grupo e digests. O oráculo verifica retorno, estabilidade, orçamento e unicidade da linha do método antes da aprovação por focused.passed, que exige o resumo e rejeita FATAL. Apenas passed aprova. Erros de entrada, criação de processo ou gravação cabem ao coordenador como tentativas inválidas. O limite de leitura combinado não reserva memória total ou disco e não cobre gravações futuras de descendentes ou logs de outras sessões. Planejar cotas e coleta desses produtores separadamente. Nenhum controle de fatal intencional em Rust foi introduzido.

## Evidência sintética

[Fixture privada](../../../tests/reconstrucao/rust_case.py) no macOS 27.0 arm64 com Python 3.11.6. Os nomes em formato Rust, manifesto, listas e bytes de CLI são inventados. O executável Python auxiliar emite textos simulados e registra argv. Para o sinal deliberado ele encerra apenas a si próprio. Para timeout confirma que é o líder da sessão criada. Um seletor por comando, recibos com prefixo run-20261229-.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "tests.reconstrucao.rust_case.RustAdapter.test_${SUFIXO}"
```

| ID | SUFIXO | Red | Green | Refactor |
|---|---|---|---|---|
| R242-RSA1 | identity | 070017.r93Hs2T2 | 070052.0Y5trC9A | 070113.smwk9HFO |
| R242-RSA2 | catalog | 070017.SqQdz6Ob | 070053.248u6O2e | 070114.XLmrvPrw |
| R242-RSA3 | selection | 070018.HiUrNWMF | 070053.hgDxpuX6 | 070114.eT0ooNhz |
| R242-RSA4 | outcomes | 070018.YvkVM4XZ | 070054.RcK7tg1b | 070115.PxymhAbg |

Os quatro Reds saíram com 1 por ausência de recusa de identidade, conjunto vazio, ausência de recusa de seletor e resultado indisponível. Cada Green e Refactor saiu com 0, um método executado. A refatoração isolou _verdict para ler apenas o tamanho previamente conferido mais um byte de detecção de crescimento. Context Mode local sobre fontes consultadas de focused e helper da CLI, processamento de logs e resumo Git daily/RTK. Sem validação real de Rust, descoberta de legado ou execução da AET-254.
