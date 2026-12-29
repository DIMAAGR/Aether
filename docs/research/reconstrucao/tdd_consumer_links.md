# AET-253 · Vínculos entre consumidores Rust e entradas congeladas

## Plano

O inventário histórico de `tools/architecture/inventory.py` preserva arquivos inteiros e blocos de teste em arquivos editáveis. Um consumidor editável pode passar a incluir outra fixture histórica sem tocar em nenhuma das duas. A comparação por conjunto de entradas ou hash isolado deixa escapar a troca entre dois símbolos e também entre duas operações no mesmo corpo. Objetivo desta frente é fechar essa lacuna específica sem substituir a prova de inventário.

Na imagem do índice Git em 08662da8 com redistribuições em andamento, a busca lexical preliminar sobre 1039 fontes Rust deu 222 linhas candidatas, incluindo comentários, exemplos dentro de strings, assembly inline e macros com argumento variável. Há referências de produto em app_snapshot, boot_files, admission, facades/app_ops e settings/table e referências sob cfg(test) e nas próprias provas. Em recursos.rs a referência antiga a presenter.rs foi sinalizada à coordenação. A imagem autoritativa para mapear os destinos é a dos blobs preparados, nunca a árvore com as edições pessoais.

O novo comando viverá em tools/architecture/consumers.py. Usar a gramática lexical existente para excluir comentários aninhados e strings sem interpretar a fonte como programa. Registrar o arquivo consumidor, símbolo, posição relativa dentro dele, operação, classificação de contexto, destino normalizado e SHA-256 dos bytes daquele destino. Comparar todos os vínculos congelados, inclusive ausentes e inesperados, com o TSV revisado e validar cada hash contra legacy.json. Separar arquivos totalmente congelados dos que só têm oráculos inline. Não usar número de linha como identidade. Listar as demais entradas sem torná-las novas autorizações ou alegações de build. Não usar conteúdo de macro para abrir caminhos do host. Saída de proposta em stdout, verificação normal exclusivamente contra o índice preparado. Responsável pela integração revisa antes de aceitar um novo inventário. Reversão pela retirada do verificador e de seu relatório, sem mudança nas proteções preexistentes.

| Caso em tests.reconstrucao.consumer_links.ConsumerLinks | Controle previsto |
|---|---|
|R253-LINK1 test_swap|Trocar duas entradas congeladas inclusive com bytes idênticos e preservar o conjunto de arquivos.|
|R253-LINK2 test_identity|Reorganizar linhas sem mudar símbolo. Trocar símbolo, ordem, operação, caminho de módulo, cfg e número de referências.|
|R253-LINK3 test_staged|Por meio de imagem sintética verificar blob trocado, falta de entrada, divergência de hash, supressão e duplicação de linha.|
|R253-LINK4 test_refusal|Comentários aninhados, literal raw, concat por diretório do manifesto, caminho absoluto ou externo, referência não resolvida.|
|R253-LINK5 test_exceptions|Distinguir código mutável, arquivos gerados, módulos de diretório e oráculos inline. Mudança de fonte não congelada sozinha não reprova.|

Os controles usarão somente dados fictícios em memória e um seletor Python por vez. Não abrir usuários, executar fixtures, compilar Rust nem rodar a suíte. A ação não expõe uma opção no runtime, CLI do produto ou Settings.

## Levantamento final

[Índice de consumidores](indices/consumidores.tsv), reprodução local 054218.f9EeEMh2, SHA-256 `50abe5fcf7c905219674e15de45984d4be1601f6698368c19ca888f133ae6b16`. O levantamento preliminar 054025.U1pw8nlk tinha 255 vínculos e um destino ausente. Após correção pela coordenação no índice de recursos.rs há quatro referências no lugar do caminho antigo de presenter e nenhum destino ausente. A imagem 054126.Vs8WUbc0 e a saída após refatoração foram idênticas. Corrigida a identificação da função cujo retorno contém ponto e vírgula em tipo de array, também mudou a classificação de contexto de uma referência.

| Âmbito lexical | Congelada | Origem com testes inline | Mutável | Gerada | Diretório |
|---|---:|---:|---:|---:|---:|
|source|20|12|90|5|0|
|cfg(test)|38|6|5|0|0|
|test-file|44|3|31|0|4|

São 258 operações em 77 arquivos consumidores, com 222 destinos distintos. Há hash de 214 arquivos distintos. São 141 usos de include_str!, 74 de include_bytes!, 39 atributos path para arquivo e 4 para diretório. Nenhum include! direto na imagem. A parte obrigatória contém 102 vínculos entre 36 consumidores e 83 arquivos congelados, distribuídos em 91 include_str!, 5 include_bytes! e 6 atributos path. As classificações de escopo são locais e mutuamente exclusivas. A marca literal de teste prevalece sobre o caminho. Um arquivo em tests ou de nome tests.rs recebe test-file quando não há essa marca. source inclui também ferramentas e evidências. Não representa prova de execução ou compilação de qualquer configuração.

Dos 20 vínculos source congelados, 19 partem de src. A tabela a seguir identifica o uso direto antes de qualquer interpretação transitiva. O TSV discrimina cada operação, incluindo repetições em uma função.

| Consumidor | Uso observado | Vínculos |
|---|---|---:|
|core/app/activity/app_snapshot.rs|CLASSPATH, NATIVE e DATA_STATFS para a imagem de sessão|3|
|core/app/activity/boot_files.rs|GRAPHICS, data_geometry, managed_framework e stage. Manifestos, geometria e firewall entram na preparação do ambiente|7|
|hosted.rs|bionic_resources e m03 da infraestrutura diferencial importados por caminho pelo executável|2|
|android/admission/mod.rs|SIGNED e VERIFIED com as listas de admissão|2|
|android/facades/app_ops.rs|TABLE de operações|1|
|android/settings/table.rs|GLOBAL_KEYS, SYSTEM_KEYS, SECURE_KEYS e Store::fresh::ROWS|4|
|tasks/evidencias/141/catalog.rs|módulo catalog, insumo de uma evidência histórica|1|

Não classificar todo tests como removível. A mesma captura de statfs alimenta DATA_STATFS em app_snapshot e data_geometry em boot_files. As duas entradas de hosted ligam o binário a módulos de tests, cujas próprias leituras podem aparecer como test-file. A importação não demonstra despacho de cada operação de laboratório. Em package/contents.rs as entradas de fonte fazem parte da marca de código. Um arquivo que apenas hospeda um teste inline continua editável fora dos blocos congelados. Por isso a impressão completa desse arquivo é informativa aqui e a garantia dos corpos segue a cargo de inventory.py.

## Método e fronteiras

* Staged lê ls-files --stage -z uma vez e aplica migration.tracked para exigir arquivos regulares, caminhos válidos e stage zero. Um único cat-file --batch recebe identificadores capturados, sem objetos de substituição. Os destinos são buscados por nome exato no mapa, nunca por acesso ao caminho em disco. O comando exige o hash de legacy.json já publicado em tools/architecture/README.md. A leitura não mistura arquivos locais com o índice, não lê env do build e não inicia Cargo.
* sites descarta fontes sem os marcadores, usa inventory.tokens para separar tokens de comentários aninhados e strings, valida pares e acompanha os escopos. owner identifica funções, impl, módulos, macros e constantes. Cada site recebe o número relativo dentro do símbolo. Uma quebra de linha ou função alheia não muda a chave. Trocar dois alvos de mesmo hash em um corpo muda os pares posicionais. Não se armazena hash do consumidor inteiro porque isso vincularia cada linha de código editável ao congelamento.
* literal, targets, template e resolve tratam caminho relativo, concat literal e CARGO_MANIFEST_DIR pelo manifesto ancestral. As duas listas revistas expandem os ícones do Studio e os quatro artefatos de sessão. O launcher completa as cinco entradas OUT_DIR. O traço no hash assinala ausência de bytes de build ou diretório inline. A expressão dinâmica sem forma reconhecida e cfg_attr que escolhe path exigem investigação explícita. Para arquivos normais, links calcula o SHA-256 uma vez por destino na varredura e reaproveita o resultado para sites repetidos.
* snapshot escreve uma proposta completa em stdout. check exige o TSV do índice, não grava nada e compara multiconjuntos dos vínculos congelados, inclusive operações ausentes, novas e duplicadas. Revalida o SHA-256 frente ao arquivo totalmente congelado no manifesto. Alterar apenas o hash no TSV para ratificar uma entrada trocada continua sendo erro. O status 1 representa divergência e 2 entrada ou execução inválida. Mudanças em itens informativos aparecem no novo snapshot, não tornam a fonte inteira imutável.
* Limite de confiança. O ledger precisa de revisão independente. Trocar consumidor e simultaneamente aprovar outro TSV pode sancionar uma troca. Não regenerar automaticamente durante check. Não há prova de reachability, de equivalência entre modos de Cargo ou de resolução por rustc. Entradas indiretas por mod sem path, macros geradoras, aliases de macro, scripts, cfg herdado de outro arquivo, build.rs lendo arquivos em tempo de execução e caminhos internos de módulos inline aninhados exigem revisão própria. As cinco saídas geradas ainda precisam de recibos do build. Nosso relatório não substitui a conferência de presença, permissões e integridade de todo o legado.

## TDD focal

Os dois controles adicionados após o levantamento cobrem a ocorrência concreta de uma assinatura com retorno de array e o tratamento explícito de listas de ícones e path condicional. Ambiente macOS 27.0 e Python 3.11.6. Comandos a partir da raiz, um método por vez, prefixo dos recibos `run-20261229-`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 env PYTHONDONTWRITEBYTECODE=1 python3 -m unittest "tests.reconstrucao.consumer_links.ConsumerLinks.$METODO"
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -B tools/architecture/consumers.py snapshot
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -B tools/architecture/consumers.py check
```

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
|LINK1|test_swap|053925.MLm8DMsA|054021.aWc5eUnr|054217.1fxjErfZ|
|LINK2|test_identity|053925.QcVvBqX3|054021.9MhI1Niq|054217.ywRN4VI0|
|LINK3|test_staged|053925.9Rc86LB7|054021.nw9Nx61e|054217.XekzE0bM|
|LINK4|test_refusal|053925.prTt72a2|054021.ahXLt3zA|054217.wZlJkMRG|
|LINK5|test_exceptions|053926.PfU9SgMy|054021.oGHHmLBC|054218.5c52E3vM|
|LINK6|test_context|054110.RwYzdVCe|054125.lgpYtfKM|054218.UIEEfBC0|
|LINK7|test_templates|054110.amOIkFgN|054126.tiPIqVJd|054218.7LvDhNGR|

Os primeiros cinco acionamentos em 053906 falharam por importação enquanto o módulo novo ainda não existia e não contam como Red. Os Reds 1–5 foram obtidos com a API vazia antes da implementação, por ausência de registros ou recusas. Nos outros dois havia associação incorreta ao módulo e omissão silenciosa do caminho condicional. Os sete controles ficaram verdes, incluindo a troca de fixtures de mesmo conteúdo. Depois separei a expansão de template e a identificação de dono, delimitei as marcas de teste por tokens e reduzi buscas nos tokens sem atributos. Sete repetições verdes com um caso por recibo. O ensaio de imagem preparada é sintético, a execução sobre os blobs do índice é verificação distinta. As consultas usaram Context Mode no índice local para localizar as estruturas e processar inventário e logs. A primeira consulta com regex e uma contagem com import ausente foram corrigidas antes do cálculo. daily/RTK apenas para resumos Git. Nenhum resultado filtrado foi usado como prova.

A verificação real sobre o índice com o TSV preparado, HEAD 74d13878, terminou em 054336.cLtElCoD com status 0, stdout e stderr vazios. Nenhuma divergência no domínio obrigatório detectada. Não há aceite implícito das dependências dinâmicas ou de caminhos fora desse domínio.
## Composição de governança

R242-CI6 injeta a troca de entrada como falha isolada. Antes da integração, 054805.kJFjKc3o retornou sucesso global indevido. A etapa consumers de governance.py executa check no índice em paralelo lógico com a integridade dos bytes. Ambas independem de Cargo. A falha de uma não suprime os relatórios independentes e o stderr é preservado. Green 054824.b817b5kI, CI2 054824.BssirkbZ e CI4 054824.54jqUItZ. Os pilotos simulam produtores e não disparam o workflow. O fluxo completo deve usar um checkout limpo, pois as verificações da árvore e do índice podem divergir numa sessão de edição.
