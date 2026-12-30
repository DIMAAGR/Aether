# AET-241 · Ambiente de instalação

Recorte 606–625 da fila original `wave2/pacotes.queue.tsv` (SHA-256 verificado
`3974c9002184883c5f894938dbf0709009cfc6fd8af2ea8e322fa31f916a55d5`).
Referência inicial `372f016a`, ramo `marco/m07.5`. Aplicam-se as
[origens e vigência](requisitos.md) e o [fluxo incremental](../../../tools/architecture/README.md#incremental-requirements).
As linhas abaixo são as dos originais locais antes do piloto. As posições da
fila mudaram. O grafo `2f965ade` estava duas revisões atrás no início e três
na consulta de impacto. A revisão independente e o recibo incremental sobre
o grafo atualizado continuam pendentes. A fila permanece intacta.

## Plano e critério

Confrontar o dono de cada operação com os consumidores, separar custo de
CPU, alocação e espera por arquivo, e só alterar o trabalho local removível
com um teste discriminante. Preservar a ordem dos erros, limites, caminhos,
esquema e representação dos arquivos. Medir reutilização de buffers no item
624 e reverter a mudança local se qualquer controle falhar. Não há capacidade
configurável nova para Settings, política QGK ou alteração Android.

## Decisões por método

Em todas as linhas, a execução é síncrona, sem thread, trava, relógio ou
emissão própria de log. O tempo indicado é custo algorítmico inferido,
sem medição de latência. A espera de E/S se concentra em 609–611.
`Failure` transporta o diagnóstico até o chamador. Manter no subsistema
significa preservar o contrato AET em vez de transferir seu conhecimento
ao Core. Os comprimentos são em bytes.

| ID | Método e linha | Dono, duplicação, custo e decisão |
|---|---|---|
|606|container · Rule::label 35|Manter a tabela de rótulos AET usada pela formatação. Seleção constante de texto estático, sem cópias.|
|607|Failure::new 62|Construtor único de regra e detalhe. Move String ou copia o texto emprestado em tempo linear. Manter no erro local.|
|608|Failure::fmt 71|A apresentação usa label e escreve no destino do chamador em tempo linear no detalhe. Não duplica a tabela. Manter em Display.|
|609|entry 91|Consulta metadados sem seguir o último link, discrimina tipo e ausência. Uma consulta por chamada mais o caminho. Manter a tradução de regras AET. Não garante estabilidade entre consulta e abertura.|
|610|read 115|Abre e lê até limite mais um, tempo e memória proporcionais aos bytes lidos. O segundo limite cobre crescimento após entry. Preservar ambos e o erro específico.|
|611|validate 138|Coordena diretório, manifesto, base e splits em ordem. Soma de leituras, hashes, inspeções e ordenação das ABIs. O auxiliar inspect 133 compartilha inspeção e digest. Evitar paralelismo que eleve memória ou troque o primeiro erro. Preservar no subsistema.|
|612|manifest · field 69|Acrescenta campo e causa em tempo linear no texto, só na falha. Reaproveita Failure e mantém vocabulário local.|
|613|hex da fila 71|Já compartilhado em core/foundation/identity.rs 13 por android/admission/digest.rs 49. Verifica comprimento e até 64 bytes sem alocar. Manter dono atual. container_package 75 é outra função, limita o nome e delega a package_name.|
|614|base_path 81|Valida prefixo, extensão e até dois componentes com predicado comum. Busca linear e fatias emprestadas. As regras de caminho pertencem ao AET.|
|615|schema 101|Separa versões em tempo linear. Conversão de até cinco dígitos por parte, com regra de zeros própria. Manter separada dos inteiros JSON de 622.|
|616|Manifest::parse 116|JSON até 16 KiB, buscas lineares por chave conhecida e ordenação dos campos desconhecidos. O esquema determina precedência de erros. Avaliar compartilhar extração com 625 apenas se preservada a escolha da chave recusada.|
|617|Manifest::splits 199|Empresta fatia ou valor vazio em tempo constante. Evita cópias em inventory.rs 18. Manter o acesso local.|
|618|Manifest::split_path 204|Busca a pasta e formata o caminho em tempo linear. Reutiliza split_file de admission. Manter aqui a escolha da pasta.|
|619|Manifest::generation 210|Retorna geração ou 1 em tempo constante, compartilhando a regra de legado com a CLI. Manter no modelo.|
|620|Manifest::installed 215|Serialização linear no registro mais releitura por parse. Reutiliza quoted e write_array. A releitura valida a publicação e evita outra implementação do leitor. installed_at vem dos dados.|
|621|Details::take 300|Coordena buscas por campo, listas, versões e linhagem com passagem linear pelos certificados. Reutiliza 622–625. Manter a compatibilidade de versões no manifesto.|
|622|number 302|Conversão genérica em tempo linear nos dígitos, compartilhada pelos tipos numéricos de Details. Manter o erro por campo.|
|623|list 309|Até 32 itens, custo proporcional aos textos verificados. Move strings e parametriza validação de signatários, linhagem e ABIs. Manter o limite local.|
|624|splits 389|Um a 64 objetos. Remover dois clones por entrada e a ordenação de chaves. Preservar comparação ASCII entre pares, até 2.016 comparações de nomes de até 200 bytes. Manter aqui o formato AET e em admission a gramática do nome.|
|625|ManifestInstallSource::parse 419|Até cinco buscas lineares no objeto, valida pacote por container_package e origem de 0 a 5. A recusa de sobras usa a primeira chave restante, diferente da ordenação de 616. Manter local.|

## Piloto 624 e evidência de 30/12/2026

GitNexus Cypher distinguiu o acessor de mesmo nome da função livre.
Impacto ascendente desta última até profundidade cinco apontou só
`Details::take`. A conferência das fontes pelo Context Mode estendeu o
fluxo a `Manifest::parse`, à leitura em `location.rs` 104 e 320, à publicação
em `publication.rs` 85 via `Manifest::installed` e à validação solicitada
pela CLI em `container.rs` 12. A sessão relê o manifesto por descritores
próprios. O relatório da CLI não substitui essa leitura.

O piloto reserva a saída após o limite de 64, converte o objeto em par,
troca a posição se sha256 vier primeiro, valida as duas chaves e move os
textos. Recusar tamanhos diferentes de dois dispensa ordenar objetos
inválidos, embora ainda seja necessário destruir seus campos. A reserva
antecipada pode gastar espaço para até 64 pares mesmo se o primeiro for
inválido. A verificação de duplicidade permanece quadrática. Não se mediu
ganho de tempo. Para reverter, remover a reserva e restaurar a ordenação,
o empréstimo e os clones em splits, revendo apenas a asserção de propriedade.

Fixture `split_fields_move_in_either_order_and_reject_extra_keys` com
`config.pt` e o HASH dos testes. Esperado e observado após o piloto,
os dois endereços de armazenamento são preservados nas duas ordens e
uma chave extra resulta em Rule::Field. O caso já existente de schema 1.4
cobre ainda duplicata, variação ASCII, ordem e nome recusados.

macOS 27.0, rustc 1.100.1, edição 2024. O arquivo local
`target/env624-uu1iwtuh/focus.rs` inclui os originais de manifest, JSON
e identity por caminho e as linhas 15–76 de container.rs e 11–13, 32–38,
49–68 de android/admission/digest.rs nos módulos correspondentes.
Reprodução focal nesse diretório com
`rustc --edition=2024 --test -A dead_code --cfg 'feature="keystore"' focus.rs -o focus`
e `./focus manifest::tests`. Sem Cargo, integração, diferencial ou M00.
Execuções em evidence-run com máscara original restaurada no subprocesso.

| Recibo local run-20261230- | Resultado |
|---|---|
|141456.5B0P2YRY|101. Seis passaram e o teste novo falhou na comparação dos endereços.|
|141517.lXsRP7Rg|0. Sete passaram, dois de outros módulos filtrados.|
|141524.UCHzgfNc|1. rustfmt identificou divergências novas e anteriores no mesmo arquivo.|
|141612.XOCW2bHQ|0. rustfmt --check e repetição focal após formatação.|

GitNexus detect_changes incluiu também split_path e Details::take pela
formatação. As contagens globais incluem frentes paralelas. Consultas
ctx_resume, ctx_search, ctx_batch e ctx_execute sob o prefixo
`aether-v1/d96463b6f8f59c6b/`. A pasta não era uma fonte única. A seleção
por arquivo usou CTX_FILE após uma tentativa inválida com FILE. O seletor
file recusou o caminho externo dos recibos. A agregação dos resultados
usou o coletor local via Python no ctx_execute. RTK por daily para status
e estatística do diff. Leitura direta limitada à skill. Sincronização,
recibos de governança e atualização do índice cabem à coordenação.
