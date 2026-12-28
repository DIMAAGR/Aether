# AET-247 · Uma versão do manifesto por leitura admitida

Base ed262133, macOS arm64. [Recorte anterior](tdd_custo_container.md). Em `visual/container.rs` 1296–1324, `checked_directory` localiza a instalação e descarta o retorno de `checked_receipt`. Em 1369–1376 `admitted_bytes` lê o arquivo novamente e verifica apenas o digest base. Em 439–446 `admitted_splits` também relê e compara somente a sequência de digests após mapear. Uma substituição durante o trabalho não era reavaliada. A consulta do diretório para permissões, launcher e tamanho da janela não carrega APK e conserva seu contrato. Não fundir autorizações entre operações.

Em `visual.rs` 354–359, 625–631 e 892–914, resolução, preparação e reconstrução usam o leitor de bytes. `install_with_options` 1099 e 1106 também. `splits::of` retorna cedo sem splits, caso contrário combina na ordem admitida e inspeciona bibliotecas. `versioned_receipt` lê o objeto privado com tamanho limitado e confere o pacote. `stored_checked` 1212–1222 possui a proteção necessária para os leitores de hash. Reutilizar a mesma abertura e rechecagem de identidade sob o diretório fixado para os dois leitores. A comparação final não impede escritas futuras. A fase não muda confiança no assinante, autorização, lock ou Settings.

- R247-AR1. Uma localização e um parse por operação. Conteúdo e ordem preservados. Recusar divergência da admissão antes de ler dados. Distinguir hash do arquivo divergente. Não reaproveitar manifesto entre chamadas.
- R247-AR2. Trocar o manifesto durante o hash base, por cópia idêntica ou por declaração de splits diferente. Reprovar os dois casos, inclusive o primeiro por identidade. A abertura da verificação final não deve ler ou analisar o JSON outra vez.
- R247-AR3. Fazer a mesma troca durante a leitura dos splits. Verificar ordem, nomes, hashes e erro de conteúdo antes de retornar mapas ao chamador.
- R247-AR4. O caminho de `base_with_digest`, `base_mapped_with_digest` e `others` começa duplicando o descritor da raiz para logo descartá-lo ao entrar em `package`. A gramática de `environment/manifest.rs` 80–93 exige dois ou três componentes. Aplicar a navegação do leitor de streaming, inclusive a versão com geração intermediária. Medir se o primeiro descritor é o original. Preservar limite de tamanho, checagem de versão, modos e verificação de hashes. As leituras de objetos continuam a cargo de private_files. Ao falhar, descartar os resultados intermediários. Reverter pela unidade se mudar a ordem de validação ou o tipo de erro de dados malformados.

Provar com arquivos e metadados reais em diretório temporário privado, hash e esquema instrumentados. A comparação nativa de versões é a do produto. Em paralelo manter provas R247-E1 e R247-C com as mesmas asserções, alterando somente a lista de funções extraídas quando houver novas dependências. Nenhuma execução do legado.

## Discrepância encontrada na revisão

R247-AR5 e AR6. Os leitores de mapa e bytes delegam abertura a open_private_object por map_versioned_object e read_versioned_object. O de streaming replicava modo, tipo, nlink e limite sem conferir proprietário. Reunir a checagem no adaptador. Provar estaticamente que a mesma operação vem antes do hash e que a comparação posterior continua obrigatória. Em piloto com objeto privado e metadados reais, injetar divergência apenas na leitura de UID do diretório sem mudar o dono de arquivos da máquina. Exigir InvalidData antes de qualquer hash. O teste desafia o consumidor e o contrato de abertura, sem executar chown. Preservar a trava local e o resultado do hash.

## Resultado em 28/12

macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. Prefixo run-20261228-. Executar com evidence-run, python3 -B -m unittest e o seletor completo de [cases.tsv](../../../tests/reconstrucao/cases.tsv). O [piloto](../../../tests/reconstrucao/admitted_read.py) verifica inode de destino e descritor emprestado, compara os bytes conhecidos no lugar de SHA e simula o parser. A troca do arquivo é um rename real durante o cálculo. O teste não é uma prova de concorrência do sistema completo.

| Caso | Red | Green | Refactor |
|---|---|---|---|
| R247-AR1 | 202905.tdghA17W | 203511.xKMVKbXU | 205031.dvph3EHV |
| R247-AR2 | 203001.Q8p4PdSD | 203517.9RGeMCB5 | 205031.4t3gPcmT |
| R247-AR3 | 203011.n9FU20Cq | 203519.EgzhCdQC | 205032.AFguD9Jg |
| R247-AR4 | 203021.4eZzhBqB | 203522.0c7XrZ11 | 205032.vFCRclHp |
| R247-AR5 | 204711.RmvdD24X | 204912.AiDVQt0a | 205033.DB8g7zqg |
| R247-AR6 | 204845.vOjtVqTr | 204912.25nThgRM | 205033.DnE5ymUv |

AR1 caiu de dois parses para um em cada leitor. O hash base e os dois hashes de split não foram eliminados. AR2 e AR3 antes retornavam bytes e mapas em caso de troca, agora recusam. AR4 reduziu de 3 a zero as primeiras aberturas sobre cópia do descritor da raiz. Em AR5 e AR6 o mesmo contrato de objeto privado dos outros leitores passou a recusar o objeto estrangeiro antes do hash. A abertura de versão final continua obrigatória. Os seletores existentes C1–3 e E1 tiveram apenas a extração de dependências atualizada, sem alterar as asserções. C1 205033.dO3OuzvV, C2 205034.ZND5lxFc, C3 205034.0HUooJHA e E1 205034.CMy2oWYU passaram. [Revisão independente](revisao_container_fluxos.md) separa os pontos ainda pendentes de publicação, notificação e confirmação da instalação.
