# Auditoria de armazenamento e deduplicação de artefatos

Auditoria somente leitura feita em 10 dez. 2026 no Mac de desenvolvimento. A auditoria não excluiu, moveu nem reescreveu arquivos. As fases 1 a 4 da migração, aprovadas depois, estão em [Execução das fases 1 a 4](#execução-das-fases-1-a-4).

## Método

- Ocupação por `du -sk`, que conta blocos alocados por inode. No APFS, `du` conta cada clone por inteiro.
- Varredura de `target/` com [scan.py](scan.py):
  - tamanho lógico (`st_size`) e alocado (`st_blocks`);
  - hard links agrupados por inode;
  - SHA-256 apenas dos arquivos com tamanho repetido, a partir de 4 KiB;
  - tipo pelo conteúdo (ELF, DEX, zip, `.apk`, `.jar`, `.apex`).
- Espaço físico pelo endereço do primeiro extent de cada cópia, obtido com `fcntl(F_LOG2PHYS_EXT)`. Cópias com o mesmo endereço físico são clones APFS que já compartilham blocos. A consulta respondeu para as 46.153 cópias duplicadas.
- Classificação de cada diretório de `target/differential` pelo nome:
  - citado pelo código em `src` ou `tests` (insumo);
  - citado só em `tasks`, `docs` ou README (evidência);
  - não citado.

  A classificação é heurística. Parte das evidências aponta para logs do `evidence-run`, não para `target`. "Não citado", portanto, não significa descartável.
- Mecanismos de cópia medidos num arquivo aleatório no mesmo volume, comparando os extents físicos.

`df` não serviu para medir clones: com o sistema ativo, a variação do espaço livre tem ruído maior que os 256 MiB do teste.

## Ocupação atual

O volume de dados tem 228 GiB, com 8,3 GiB livres (96 % em uso).

| Área | `du` | Observação |
| --- | --- | --- |
| Checkout do Aether | 21,8 GiB | 99,8 % em `target/` |
| `target/differential` | 19,0 GiB | 346 diretórios de execução |
| `target/quickcore` | 1,6 GiB | Builds Cargo de migração e conclusão |
| `target/debug`, `release`, `jit`, `m05-aosp-profile` e outros | 1,1 GiB | |
| Logs do `evidence-run` | 0,41 GiB | 4.744 execuções |
| AVD `Aether_API35_16K` | 2,6 GiB | AVD de referência do projeto |
| Outros AVD | 7,0 GiB | Não pertencem ao Aether |
| SDK Android | 14,7 GiB | |
| ↳ NDK | 8,3 GiB | Versões 27.0, 28.2 e 29.0. O projeto cita apenas a 28.2 |
| ↳ Imagem `android-35/google_apis_ps16k` | 3,8 GiB | Usada pelo AVD de referência |
| Distribuições Gradle | 1,4 GiB | 8.14.1 (fixada pelo instalador) e 8.14.3 |
| Toolchain Rust | 1,3 GiB | |
| Cache do pip | 0,39 GiB | |

### Tamanho lógico e espaço físico em `target/`

| Medida | Valor |
| --- | --- |
| Arquivos regulares | 196.083 caminhos em 188.936 inodes (7.147 hard links extras) |
| Tamanho lógico | 21,5 GiB |
| Alocado, contado por `du` | 21,75 GiB |
| Já compartilhado por clones APFS | 6,8 GiB |
| Físico estimado | 14,95 GiB |
| Cópias físicas redundantes | 9,0 GiB |
| Conteúdo único estimado | cerca de 5,9 GiB |

`du` superestima o diretório em 6,8 GiB, porque essa parte já são clones. Os 9,0 GiB restantes são cópias reais de conteúdos idênticos.

## Desperdício identificado

### Por origem

| Origem | Desperdício físico | Cópias extras |
| --- | --- | --- |
| Snapshots convidados: APEX ART, framework e áreas de propriedades | 6,27 GiB | 10.746 |
| Artefatos de build Rust (`rlib`, `rmeta`, `deps`) | 1,37 GiB | 2.078 |
| Outros | 0,79 GiB | 17.412 |
| Imagens de sistema de arquivos (payloads e `mac.img`) | 0,25 GiB | 57 |
| Árvores de trabalho de checkouts AOSP | 0,24 GiB | 4.958 |
| Objetos Git de checkouts | 0,09 GiB | 103 |

### Por tipo de artefato

| Tipo | Grupos | Desperdício |
| --- | --- | --- |
| ELF | 269 | 2,45 GiB |
| JAR | 50 | 1,29 GiB |
| APK | 17 | 0,58 GiB |
| Imagens | 6 | 0,23 GiB |
| Demais (`.dat`, protos, áreas de propriedades, metadados Rust) | 6.104 | 4,45 GiB |

Por tamanho, o desperdício se divide assim:

| Tamanho do arquivo | Desperdício |
| --- | --- |
| Menos de 1 MiB | 2,55 GiB |
| 1 a 10 MiB | 2,70 GiB |
| 10 a 100 MiB | 3,76 GiB |

### Maiores grupos

| Arquivo | Tamanho | Cópias | Cópias físicas | Diretórios |
| --- | --- | --- | --- | --- |
| `icudt75l.dat` | 26,7 MiB | 169 | 60 | 145 |
| `libart.so` | 12,3 MiB | 171 | 62 | 146 |
| `core-oj.jar` | 5,6 MiB | 173 | 65 | 147 |
| `framework.jar` | 41,3 MiB | 9 | 9 | 9 |
| `framework-res.apk` (Google) | 33,8 MiB | 9 | 9 | 9 |
| `libc++.so` | 1,0 MiB | 355 | 216 | 149 |
| `services.jar` | 20,5 MiB | 9 | 9 | 9 |
| `framework-res.apk` (perfil AOSP) | 34,1 MiB | 5 | 5 | 1 |
| `mac.img` (payload ART refeito) | 39,9 MiB | 4 | 4 | 2 |
| `system-sdk.jar` | 39,8 MiB | 3 | 3 | 3 |

Cerca de 145 diretórios de execução têm uma cópia do conjunto de runtime ART: APEX, ICU, bibliotecas Bionic e Binder e JARs do classpath.

### Checkouts AOSP

`target/` contém 33 clones Git, com 1,37 GiB no total. Onze projetos aparecem duas ou três vezes na mesma revisão:

| Projeto | Cópias | Total |
| --- | --- | --- |
| `external/boringssl` | 3 | 407 MiB |
| `external/selinux` | 3 | 122 MiB |
| `external/e2fsprogs` | 2 | 82 MiB |
| `system/core` | 3 | 50 MiB |
| `external/pcre` | 2 | 41 MiB |
| Demais seis | 2 ou 3 | 52 MiB |

As cópias ficam em `aet-029`, `aet-030-apex-host-tools`, `aet-030-apex-host-tools-clean` e `aet-030-closure-audit`. O diretório `-clean` é intencional: ele provou que dois diretórios independentes produzem ferramentas idênticas. Essa prova continua válida mesmo depois que a fonte for compartilhada.

### Mecanismos de cópia medidos

| Mecanismo | Clona no APFS |
| --- | --- |
| `std::fs::copy` do Rust 1.100 | Sim (`fclonefileat`) |
| `cp -c` e `ditto --clone` | Sim |
| `shutil.copyfile`, `copy2` e `copytree` do Python 3.11 | Não |
| `Path.write_bytes` | Não |
| `cp` e `cp -R` sem `-c` | Não |

Isso explica a distribuição. Os snapshots criados pelos harnesses Rust já compartilham blocos. Os harnesses Python fazem cópias físicas. Por exemplo, `binder-domain.py` copia `aet-029/property-snapshot` com `copytree` e grava o conjunto ART com `write_bytes` em cada cenário (`success`, `partial`, `timeout`). `managed-probes.py`, `art-assets.py` e `art-high-heap-apex.py` fazem o mesmo.

A semântica de clone foi verificada no volume:
- o clone compartilha todos os extents;
- uma escrita de 4 KiB no clone separa só os blocos afetados;
- o original continua intacto;
- o clone tem inode próprio e `st_nlink` igual a 1.

### Execuções em `target/differential`

| Classe | Diretórios | `du` | Após deduplicação |
| --- | --- | --- | --- |
| Insumo citado pelo código | 29 | 4,14 GiB | cerca de 3,2 GiB |
| Evidência citada em docs ou tarefas | 58 | 3,87 GiB | cerca de 1,2 GiB |
| Execução nomeada, não citada | 218 | 9,47 GiB | cerca de 0,17 GiB |
| Execução `mktemp`, não citada | 42 | 1,50 GiB | cerca de 0,20 GiB |

Quase todo o volume das execuções não citadas repete conteúdo que os insumos e as evidências também guardam. Depois da deduplicação, excluí-las liberaria só cerca de 0,4 GiB. A deduplicação, portanto, obtém quase toda a economia sem tocar nas evidências históricas.

### Logs

Os logs do `evidence-run` ocupam 0,41 GiB. Com `zstd -19`, as 400 execuções mais recentes caíram de 15,4 MB para 0,34 MB, cerca de 45 vezes menos.

## Arquitetura proposta

**Armazém imutável endereçado por conteúdo.**
- `target/store/sha256/<2 hex>/<64 hex>`, um objeto por conteúdo.
- Na inserção, o hash é verificado, o modo vira 0444 e a escrita é atômica, num arquivo temporário renomeado no mesmo volume.
- O objeto nunca é aberto para escrita. O `UF_IMMUTABLE` (`chflags uchg`) é opcional e exigiria desligá-lo para a coleta.

**Manifestos por tarefa e por execução.**
- Formato texto, versionável, com uma linha por arquivo: caminho convidado, SHA-256, modo, uid, gid e rótulo quando houver.
- Cada manifesto registra a proveniência: origem, toolchain e evidência que o produziu.
- Os pinos atuais (`worker.rs`, `framework-probe.py`, `m03.rs`) já são manifestos implícitos. O manifesto os torna explícitos, sem trocar nenhum hash.

**Materialização por clone.**
- Cada sessão recebe `clonefile(2)` dos objetos no seu próprio diretório. Em Rust basta `std::fs::copy`; em Python, `cp -c` ou `clonefile` via `ctypes`, com fallback para cópia física e o fallback registrado.
- Clones e não hard links: o hard link compartilha o inode, propaga mutações e muda o `st_nlink` observável pelo convidado. `binder-domain.py` exige `st_nlink == 1` em `/data/system/users`.
- Na materialização, o hash vem do manifesto e é conferido no objeto do armazém. O clone fica com inode próprio, de modo que o estado mutável da sessão não alcança o armazém nem outra sessão.

**Estado mutável isolado.**
- Áreas de propriedades, `/data` e logs de cada cenário continuam em diretórios da execução.
- Os dados partem de clones e divergem por copy-on-write, só nos blocos escritos.
- Nada muda no isolamento entre sessões nem na semântica de W^X dos mapeamentos, que operam sobre arquivos próprios da sessão.

**Checkouts AOSP.**
- Um espelho por projeto e revisão, como árvore somente leitura em `target/store/src/<projeto>@<revisão>`. Cada checkout é verificado contra o `resolved.xml` como hoje.
- Os builds que precisam de cópia independente partem de um clone APFS da árvore.
- Objetos Git compartilhados por `git clone --reference` ou `--shared` são uma alternativa mais leve, mas criam dependência do espelho.

**Builds Rust.**
- Os 1,37 GiB repetidos vêm de diretórios Cargo separados em `quickcore` e em execuções.
- Um `CARGO_TARGET_DIR` por toolchain e perfil, ou clones da árvore `deps` quando a execução precisa de isolamento, remove a repetição sem mudar o código gerado.

## Retenção, compressão e coleta

| Classe | Política |
| --- | --- |
| Objetos do armazém citados por algum manifesto | Mantidos |
| Insumos citados pelo código | Mantidos e materializados por clone |
| Evidências citadas em docs, tarefas ou TSV | Mantidas. Após deduplicação, só o manifesto e os bytes próprios |
| Execuções não citadas | Marcadas com idade. Remoção só com aprovação explícita, lista prévia e manifesto preservado |
| Logs do `evidence-run` | Compressão `zstd -19` após 7 dias, com SHA-256 do original no índice. O original só sai depois de conferir a descompressão |
| Objetos sem referência | Coleta por marcação e varredura, sempre com dry-run, relatório e aprovação |

O armazém não comprime objetos executáveis ou mapeados: ELF, DEX, imagens e APK. APK e JAR já são zip, e a sessão mapeia os bytes. A compressão vale para logs e arquivos frios.

## Economia potencial

| Medida | Economia | Perda de dados |
| --- | --- | --- |
| Deduplicação retroativa de `target/` por clones | cerca de 9,0 GiB | Nenhuma: mesmos caminhos e bytes |
| Compressão dos logs | cerca de 0,4 GiB | Nenhuma, com verificação |
| Remoção aprovada das execuções não citadas, após deduplicação | cerca de 0,4 GiB | Sim. Depende de aprovação |
| Fora do projeto, só com decisão do usuário | até 13,2 GiB | Pertencem a outros usos: AVD de outros projetos (7,0 GiB), NDK 27.0 e 29.0 (5,5 GiB), Gradle 8.14.3 (0,7 GiB) |

A deduplicação sozinha levaria `target/` de cerca de 14,95 GiB físicos a cerca de 5,9 GiB. O espaço livre subiria de 8,3 para cerca de 17 GiB, sem excluir evidência.

## Plano de migração incremental

Cada fase termina com a baseline M00 e com a repetição de uma amostra de casos diferenciais dos diretórios afetados. Nenhuma fase depende da AET-030 ou da AET-031, nem as bloqueia.

1. **Fase 0. Auditoria.** Este documento e o [scan.py](scan.py).
2. **Fase 1. Parar o crescimento.**
   - Biblioteca pequena de armazém e materialização, usada primeiro pelos harnesses Python que copiam o conjunto ART: `binder-domain.py`, `managed-probes.py`, `art-assets.py` e `art-high-heap-apex.py`.
   - Antes de mudar, cada harness tem seus casos repetidos; a saída precisa sair igual.
   - Nada existente é alterado.
3. **Fase 2. Deduplicação retroativa.**
   - Para cada grupo de conteúdo igual, substituir cópias por clones de um objeto do armazém. Antes, conferir o SHA-256 da cópia.
   - Gravar o clone num temporário do mesmo diretório, preservando modo, mtime e xattrs (`copyfile` com `COPYFILE_CLONE | COPYFILE_METADATA`), e renomear atomicamente.
   - Executar diretório por diretório, com dry-run e relatório, e manter os hard links existentes.
   - Começar pelas execuções não citadas e terminar pelos insumos.
4. **Fase 3. Checkouts.** Árvores AOSP por revisão no armazém. `run.sh`, `build_host.py` e as receitas da AET-029 passam a clonar dessas árvores. A prova de dois diretórios independentes continua possível com dois clones.
5. **Fase 4. Logs.** Compressão incremental com índice de SHA-256.
6. **Fase 5. Retenção e coleta.** Classificação revisada pelo mantenedor, listas aprovadas e coleta de objetos sem referência.

## Execução das fases 1 a 4

O mantenedor aprovou as fases 1 a 4 em 10 dez. 2026. A fase 5, de exclusão de execuções antigas, não foi autorizada, nem a remoção de AVD, NDK ou distribuições Gradle de outros projetos. Nada foi excluído.

### Infraestrutura compartilhada

[tests/support/artifacts.py](../../../tests/support/artifacts.py) concentra a gestão dos artefatos. Fixtures e harnesses a carregam com `runpy` e não implementam deduplicação própria.

| Operação | Comportamento |
| --- | --- |
| `clone` | `clonefile(2)` sem seguir links. Inode próprio, `st_nlink` 1 e copy-on-write. Sem clonagem nativa, ou com `AETHER_ARTIFACTS_NO_CLONE=1`, cópia física com os mesmos bytes, modos, datas e links, avisada no stderr |
| `replace_file` | Semântica de `shutil.copyfile`: o destino existente mantém o modo, e a data é a atual. Troca por renomeação atômica |
| `Store.put` e `materialize` | Objeto `target/store/sha256/<aa>/<sha256>` em modo 0444. O digest é calculado sobre o clone publicado, não sobre a origem. `materialize` reconfere o clone e recusa um objeto adulterado |
| `checkout` e `adopt` | Árvore Git por URL, revisão e recorte esparso em `target/store/git`, verificada pela revisão, pela origem e por `git status` limpo. O consumidor recebe um clone |
| `dedup` | Trocas incrementais por grupo de conteúdo, explicadas abaixo |
| `compress` | Compressão transparente do APFS (`ditto --noclone --hfsCompression`). Mesmo caminho e mesmos bytes, conferidos por SHA-256 e pelo flag `compressed` |
| `measure` | Tamanho lógico, alocado e físico. Clones com o mesmo primeiro e último extent contam uma vez |

**Como `dedup` substitui cada cópia.**
- Clona o objeto do armazém no mesmo diretório da cópia.
- Copia modo, xattrs, flags e datas da cópia original.
- Confere de novo inode, tamanho, mtime, ctime e `st_nlink`.
- Renomeia atomicamente sobre a cópia.

Cada troca precisa só de metadados, não de espaço para dados. Ficam de fora:
- arquivos com hard links;
- arquivos com flags de imutabilidade ou compressão;
- arquivos de outro dono;
- arquivos alterados nos últimos 15 minutos;
- arquivos que mudarem durante a execução.

**Execuções concorrentes e recuperação.**
- Um `flock` impede duas manutenções simultâneas.
- Uma execução interrompida deixa no máximo um temporário `.aether-artifact-*`, removido na execução seguinte.
- O diário registra digest, tamanho e caminho de cada troca. [verify_journal.py](../../../tests/support/verify_journal.py) reconfere o diário inteiro.

[check_artifacts.py](../../../tests/support/check_artifacts.py) entrou na baseline M00. Ele cobre:
- clone independente e fallback;
- recusa de destino existente;
- integridade e adulteração do armazém;
- dry-run sem efeito;
- preservação de modo, data e xattr;
- hard links preservados;
- arquivo alterado após a varredura;
- trava concorrente e limpeza de temporários;
- idempotência e escrita numa cópia sem efeito no armazém;
- compressão transparente;
- checkout verificado e recusa de checkout alterado ou de revisão ausente.

**Xattrs.** Os arquivos do projeto carregam só `com.apple.provenance`, posto pelo sistema e que não pode ser removido. Na amostra de `target/`, todos tinham o mesmo valor. O clone preserva esse valor. Se uma cópia não puder ficar com os xattrs exatos do original, ela não é trocada.

### Fase 1 · Novas execuções por clone

| Consumidor | Antes | Depois | Prova de equivalência |
| --- | --- | --- | --- |
| `binder-domain.py --session-lifecycle` (sucesso, falha parcial e prazo) | 219,6 MB físicos por execução | 2,0 MB | As 287 entradas das sessões são iguais em modo, tamanho e SHA-256. Os stdout são iguais, exceto tempos e endereços |
| `art-assets.py --project-properties` | 72,7 MB | 2,5 MB | Árvore igual à da versão anterior |
| `managed-probes.py properties --publication` | cópia física da base | clone | Android e Aether `matched`. A base manteve os 90 digests, e a sessão mudou o próprio `properties_serial` |
| `payload_equivalence.py` (APEX ART `d07ebc31…`) | cópia física da árvore e da imagem | clone | Imagem idêntica byte a byte e mesma raiz do hashtree |
| `build.py` do perfil AOSP (exportações candidatas) | cópia física | clone | Com o diretório de builds isolado, o perfil publicado continuou `1326e6aa…`, árvore igual |

Ficaram sem migrar:
- **`art-high-heap-apex.py`.** O export do Colab que ele exige não está mais no disco, então a mudança não pôde ser executada e foi revertida.
- **Cópias pequenas.** Allowlists, NOTICE e o keystore da autoridade continuam como cópia física. As chaves nunca passam pelo armazém.
- **Executáveis e páginas de `code_publication.py` e `runner_profile.py`.** Esses testes exercitam assinatura e restrições do host, então ficam como estão.

A primeira tentativa de publicação falhou porque eu capturei a base antes do `setprop debug.aether.publication before`, ao contrário da ordem do README. A versão anterior do harness falhou igual, com sessões idênticas. Na ordem correta, os dois lados passaram.

### Fase 2 · Deduplicação retroativa de `target/`

A varredura cobriu todo o `target/`. As trocas foram aplicadas em três etapas: execuções não citadas, evidências citadas e o restante, inclusive insumos e builds Cargo.

| Etapa | Trocas | Físico em `target/` | Livre no volume |
| --- | --- | --- | --- |
| Antes | | 16,83 GB | 7,44 GB |
| A · 213 execuções não citadas | 19.521 | 12,36 GB | 10,74 GB |
| B · 58 evidências | 6.755 | 9,60 GB | 13,47 GB |
| C · insumos, builds e demais | 13.966 | 6,68 GB | 16,28 GB |

O físico de `target/` caiu 10,15 GB, já com o armazém incluído e as execuções de hoje somadas. O espaço livre do volume subiu 8,85 GB. A diferença vem de execuções concorrentes do sistema e do emulador ligado.

O `verify_journal.py` reconferiu as 40.242 trocas: caminho com o digest e o tamanho registrados, `st_nlink` 1 e objeto íntegro. Nenhuma divergiu.

Ficaram de fora:
- 67 arquivos com hard links;
- 16 arquivos alterados durante a execução;
- os arquivos recentes, que uma nova passagem alcança depois do prazo.

### Fase 3 · Checkouts AOSP

| Checkout | Situação |
| --- | --- |
| Dez projetos limpos de `aet-030-apex-host-tools` (avb, e2fsprogs, fmtlib, pcre, selinux, zlib, boringssl, core, libbase, logging) | Registrados no armazém por clone. O físico mudou 1 MB |
| `run.sh` das ferramentas do payload | Os projetos limpos passam a vir do armazém. Três checkouts novos (197 MB em `du`) custaram 572 KB físicos, o índice reescrito pelo Git |
| bionic | Fica como clone direto. Os cabeçalhos UAPI têm nomes que só diferem na caixa (`xt_CONNMARK.h` e `xt_connmark.h`), e o volume APFS sem distinção de caixa nunca deixa esse checkout limpo |
| frameworks-native, boringssl `-clean` e o da AET-031 | Não registrados: o Finder criou `.DS_Store` não rastreado neles |
| skia de `build-color-space.sh` | Mantido: usa um recorte `--no-cone` próprio |

Durante a fase, o espaço livre caiu 1,06 GB fora de `target/`, sem causa identificada; o emulador estava ligado. O valor voltou antes da fase 4.

### Fase 4 · Logs

A compressão transparente do APFS foi aplicada só aos diretórios `run-*` do `evidence-run`. Os índices do Context Mode, ainda em escrita, ficaram de fora.

Nenhum log tinha mais de 7 dias, porque o mais antigo é de 6 dez. Como os logs de uma execução terminada não mudam e a leitura é transparente, a janela aplicada foi de 1 dia.

| Medida | Valor |
| --- | --- |
| Arquivos comprimidos | 701, de 277,7 MB para 16,6 MB alocados |
| Logs alocados | 443 MB para 182 MB |
| Espaço livre durante a fase | +206 MB |
| Reconferidos pelo diário | 701, nenhum divergente |

Os 2.156 arquivos pequenos não ficariam menores e continuam como estavam.

### Resultado

| Medida | Antes da fase 1 | Depois da fase 4 |
| --- | --- | --- |
| Físico em `target/` | 16,83 GB | 6,68 GB |
| Logs alocados | 443 MB | 182 MB |
| Livre no volume | 7,44 GB | 17,08 GB |

**Achados.**
- **`.DS_Store` do Finder.** O Finder grava `.DS_Store` nos diretórios de `target/`. Isso altera o perfil publicado `1326e6aa…`, que o compositor passa a recusar como "previously published fixture changed", e faz falhar a remoção de diretórios temporários. As validações não foram relaxadas. A recomendação é não abrir `target/` no Finder.
- **probe-apk.** O digest da fixture dependia da umask, porque o ZIP grava o modo Unix, e não do javac. O javac 21.0.7, 25, 25.0.5 e 27.0.1 reproduziram `f919a1b7…`. O build agora fixa os modos e aceita só essas versões maiores. A baseline passou também com umask 077.

## Riscos e salvaguardas

- **Proveniência.** Os manifestos registram hash e origem. A deduplicação troca a representação física, nunca os bytes. Cada substituição é conferida antes e depois.
- **Isolamento.** Clone, não hard link. Escritas da sessão não chegam ao armazém (medido). Objetos com modo 0444 e posse do usuário.
- **Segurança.** Chaves e autoridades (`.git/aether-m05-fixture-*`) ficam fora do armazém e de qualquer deduplicação.
- **Portabilidade.** Fora do APFS, ou entre volumes, a materialização cai para cópia física, com o mesmo resultado lógico. O CI Linux continua funcionando.
- **Medição.** Depois da migração, `du` continuará contando clones por inteiro. O relatório usa o endereço físico dos extents.
