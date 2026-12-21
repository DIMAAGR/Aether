# AET-151 — Leitura antecipada do classpath do ART

**Marco de aceite** · [M11](../docs/roadmap/roadmap.md#provas-incrementais)

**Encerrada sem ganho · hipótese refutada** · M11 · Camada Linux e plataforma macOS · segue a [AET-150](150-camada-linux.md), referência AET-133 e AET-134.

## Investigação de 18/12/2026

Fatos medidos e leitura de código, sem mudança de implementação.

**Perfil.** No perfil do SystemServer do build 44 ([profile-b44-mem44.txt](evidencias/150/profile-b44-mem44.txt)), `adler32_simd_` (libz) tem cerca de 12% da CPU ocupada. O símbolo ocupa só 712 bytes (0x8518 até `compress2` em 0x87e0), então a atribuição não vem de funções vizinhas. As pilhas levam a `DexFile::CalculateChecksum` < `DexFileVerifier::CheckHeader` < `DexFileLoader::OpenFromZipEntry`, por dois caminhos:

- `OpenBootDexFiles` em `Runtime::Init`, para o boot classpath: 212 amostras.
- `OatFileManager::OpenDexFilesFromOat` via `DexFile.openDexFileNative`, para o classpath do SystemServer: 194 amostras.

Sem imagem de boot e sem oat/vdex (`-Xint -Ximage:no-boot.art`), o ART verifica a soma de cada DEX ao abrir.

**Volume.** São cerca de 85 MiB de DEX, todos armazenados sem compressão (`none`) e mapeados direto do arquivo. O `framework.jar` tem 5 DEX e 41,3 MiB no total. O `services.jar` tem 3 DEX e 20,5 MiB. Os 19 DEX das APEX somam 17,3 MiB. O `vmmap` do worker mostra `mapped file` com COW, residência total ao fim. Não há extração para memória anônima.

**Causa.** Sobre esse volume, a adler32 custa milissegundos: 4 ms e 2 ms na segunda passada do host, com as páginas no cache. O custo está na primeira leitura das páginas.

- No host, em processo novo, a primeira passada sobre o `framework.jar` mapeado levou 340 ms e as seguintes 7 ms.
- Entre comandos com um ou dois minutos de intervalo, as páginas voltaram a ser lidas do SSD. O Mac de 8 GB tinha 7888 páginas livres (cerca de 123 MiB), e o cache de arquivos é recolhido rápido.

**Leitura fria por método** ([cold.py](evidencias/151/cold.py) e [cold2.py](evidencias/151/cold2.py)). Janelas de 40 MiB de um arquivo que ninguém leu recentemente (`system.img` do AVD), cada método na sua própria janela, em ms:

| Método | Leitura sequencial | 25% das páginas, aleatórias |
|---|---|---|
| mmap com faltas página a página | 93 a 391 | 76 a 95 |
| mmap com `MADV_SEQUENTIAL` | 96 a 103 | 67 a 72 |
| mmap com `MADV_WILLNEED` | 42 a 67 | — |
| `pread` | 26 a 42 | — |

O Linux faz leitura antecipada nas faltas de páginas de arquivo (read-around e detecção sequencial), então o mesmo acesso custa menos no Android. No macOS, `MADV_SEQUENTIAL` não ajuda e só um pedido explícito de leitura antecipada aproxima o custo do `pread`.

**Leitura de código.** Para mapeamentos de arquivo, o Aether usa o `mmap` do host (`memory/syscalls.rs`, `file::map`). Um `MADV_WILLNEED` do convidado já chega ao host (`madvise` → `anonymous::advise`). O ART não o emite para DEX aberto direto de jar (`ZipEntry::MapDirectlyOrExtract`), porque no Android esses DEX chegam pelo vdex/oat e pelo readahead do kernel. O worker hospedado compõe o BCP e o SYSTEMSERVERCLASSPATH (m03.rs, compilado por src/hosted.rs). Ele publica `framework.jar` e `services.jar` com `publish_readonly_file`, e cada um fica em `exports` (descriptors) com seu `Arc<File>`.

## Decisão proposta

O worker pede ao host uma leitura antecipada assíncrona (`fcntl(F_RDADVISE)`, sem cópia para o processo) dos arquivos do classpath que o ART vai ler por inteiro na inicialização. O pedido sai logo antes de entregar o controle ao ART. A semântica do convidado não muda: os bytes, as permissões e a ordem das syscalls do convidado continuam iguais. O aviso só antecipa a entrada no cache de arquivos de páginas que a verificação de soma lê de qualquer modo.

Alternativas avaliadas:

- **Desligar a verificação de soma.** Exige mudar o ART e retira uma verificação de integridade do convidado. Recusada.
- **`MADV_WILLNEED` em todo mapeamento de arquivo grande.** Seria leitura ansiosa de mapeamentos usados em parte (dados do ICU, fontes, recursos), com custo de E/S e de cache sob pressão de memória. Também não é o comportamento do Linux. Recusada.
- **`MADV_SEQUENTIAL`.** Sem ganho medido no macOS. Recusada.
- **vdex, imagem de boot e Nterp.** Frente estrutural do ART, sob a convenção de heap alto. Fica fora deste lote ([art-high-heap.md](../docs/research/art-high-heap.md)).

## Plano do build 45

Lote com duas frentes: esta e a busca binária em `outside`, que continua a AET-150.

- [x] `platforms/macos`: primitiva `read_advise(fd, offset, len)` sobre `fcntl(F_RDADVISE)` (`struct radvisory`), com as invariantes da FFI documentadas. `ra_count` é `int`, então arquivos maiores que `i32::MAX` vão em pedaços. O resultado é só um aviso, e um erro do host nunca muda o convidado.
- [x] `subsystems/linux`: `advise_guest_reads(paths)`. Resolve cada caminho só pela tabela de exportações somente leitura (`by_path`, a mesma resolução da abertura do convidado), sem alocar descritor do convidado e sem tocar volumes, arquivos privados nem procfs. Devolve quantos arquivos e bytes foram avisados.
- [ ] Worker hospedado (m03.rs): antes de iniciar o ART, chamar com as entradas do BCP e do SYSTEMSERVERCLASSPATH e registrar uma linha de diagnóstico com arquivos e bytes. Conferir quais jars das APEX resolvem por `exports`. Os que não resolverem ficam registrados, sem caminho alternativo.
- [x] `AddressSpace::outside`: começar a varredura pela janela de `partition_point`, em vez de percorrer `owned` inteiro (continua a AET-150).
- [x] Testes locais:
  - um arquivo publicado é avisado;
  - um caminho desconhecido, um diretório privado e um caminho de volume não são avisados;
  - `read_advise` sobre arquivo temporário, inclusive com comprimento zero e deslocamento além do fim;
  - equivalência de `outside` com a versão linear em faixas com lacunas, bordas e sobreposição parcial.
- [x] Controles negativos: o aviso não abre caminho que o convidado não abriria, e o convidado continua recebendo ENOENT e EACCES onde recebia.
- [ ] Medição: build 45 com e sem o aviso, ABBA intercalado ([interleave.py](evidencias/150/interleave.py)), 10 sessões válidas por regime, sob `caffeinate -di`. Perfil do SystemServer antes e depois.

**Instrumentos e critérios.**

- Matriz da AET-148 integral sem regressão, mais as auditorias.
- A fatia de `adler32_simd_` no perfil cai para menos de 3%.
- InitBeforeStartServices, StartServices e a abertura do Counter não pioram em mediana nem em p95. Um ganho só é declarado com a comparação intercalada.

**Riscos e reversão.**

- O aviso lê cerca de 85 MiB por sessão mesmo quando o cache já está quente. Nesse caso o custo é a consulta ao cache, sem E/S.
- Sob pressão de memória, as páginas avisadas podem expulsar outras. São as mesmas que a verificação lê logo em seguida.
- O confinamento SBPL do worker deve permitir `fcntl` no descritor que ele já tem.
- A reversão é remover a chamada no worker.

## Reprodução

```
python3 -I tasks/evidencias/151/cold.py  <arquivo grande e frio> <GiB inicial>
python3 -I tasks/evidencias/151/cold2.py <arquivo grande e frio> <GiB inicial>
```

As medidas da tabela usaram o `system.img` do AVD android-35 (16 KiB), a partir de 1 GiB (cold.py) e 2 GiB (cold2.py).

## Lote do build 45 · resultado

18/12/2026, Mac ARM64, versão 0.6.4+45.

- **Matriz 45a: 52/52. Auditorias 45a: 11/11.** No SystemServer, os 45 jars do BCP e do SYSTEMSERVERCLASSPATH resolvem pelas exportações (`files=45/45`, 96 MiB). Os outros processos resolvem 15/15 e 35/35.
- **Intercalado com cache quente** (`aet118/20261218-160915-4b48581004`, fixado com `.keep`, [interleave-b45.jsonl](evidencias/151/interleave-b45.jsonl)), 10 contra 10. Sem diferença de mediana (StartServices 4240 e 4247 ms). O aviso custou de 0,9 a 2,1 ms. O p95 do regime sem aviso veio de uma única sessão lenta, o que não basta para concluir.
- **Intercalado com framework.jar e services.jar expulsos do cache antes de cada sessão** ([evict.py](evidencias/151/evict.py), `msync(MS_INVALIDATE)`; lote `aet118/20261218-161504-9408ddc4a4`, [interleave-b45-cold.jsonl](evidencias/151/interleave-b45-cold.jsonl)). Também sem diferença: o aviso ainda levou 1,5 ms. **Hipótese refutada para esses dois jars.** O worker calcula o SHA-256 de cada jar do classpath a cada sessão (`Artifact::Classpath.open`, leitura completa por `read`), e isso já os deixa no cache antes do convidado.
- **Faltas do worker** ([faults-b45-counter.txt](evidencias/151/faults-b45-counter.txt), [task_faults.py](evidencias/151/task_faults.py), Counter com o aviso ligado). Entre 1,1 e 2,4 s depois do spawn, o worker teve 2814 pageins (cerca de 44 MiB lidos do disco). O volume é compatível com as cópias por sessão dos jars das APEX (inode novo a cada sessão, cerca de 34 MiB), que começam frias. Nelas o aviso de 1,5 ms não leu os dados. A causa ainda não foi isolada: confinamento do worker, clone APFS ou outra.
- **Observação para a próxima frente.** O worker faz cerca de 1,07 milhão de chamadas Mach em 9 s (mais de 100 mil por segundo). A hipótese é a consulta de proteção por página (`mach_vm_region`) em `accessible`.

**Decisão.** O aviso foi retirado: a primitiva `read_advise`, `advise_guest_reads`, `advisable_export`, a chamada no worker e os testes. Ele não mostrou ganho nos dois regimes intercalados, e o código sem ganho demonstrado não fica. O `outside` por janela segue no build 45 (AET-150).

Para o futuro, com prova própria:

- os cerca de 44 MiB de pageins das cópias das APEX por sessão;
- as chamadas Mach por validação de ponteiro;
- a verificação de soma, que só sai do caminho com vdex ou imagem de boot (frente estrutural do ART).

Os roteiros [cold.py](evidencias/151/cold.py), [cold2.py](evidencias/151/cold2.py), [rdadvise.py](evidencias/151/rdadvise.py), [evict.py](evidencias/151/evict.py) e [task_faults.py](evidencias/151/task_faults.py) ficam como instrumentos.
