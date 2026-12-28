# AET-227 — GApps: ler e inventariar distribuições

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-073, AET-187

**Objetivo.** Reconhecer o Open GApps e mostrar tudo o que há nele, sem instalar.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Situação em 27/12/2026.** `aether gapps inspect [--json] <zip>` pronto e testado com pacotes sintéticos. **O ZIP real ainda não foi lido**: o arquivo não foi achado neste Mac.

**Antes.** A instalação só lia um APK por vez. O ZIP usa `.tar.lz`, que o Aether não abria.

**Pedido do mantenedor em 27/12/2026.** Suportar no Aether Install a importação direta do ZIP, por seleção ou arrastando. O utilitário do macOS não extrai o pacote baixado, e o Keka extrai. Implementar em Rust, sem aplicativo externo, reconhecer a distribuição pelo conteúdo e processar cada componente sob demanda, sem descompactar tudo antes. O mesmo código atende o Install, o Settings e a CLI ([ADR 115](../docs/decisions/decisoes.md)).

**Compressão.** São duas camadas. Por fora, um ZIP. Por dentro, cada componente é um `.tar.lz`: tar comprimido com lzip, que é LZMA com cabeçalho e CRC próprios. O levantamento mediu 98 componentes. O script público de build monta o ZIP sem comprimir (`zip -0`) e usa lzip com dicionário de 128 MiB. A causa da falha do utilitário do macOS segue aberta: o `tar` deste Mac listou um `.tar.lz` de teste, o que enfraquece a hipótese do lzip.

## Trabalho

- Abrir pelo índice do ZIP e ler só os componentes pedidos. O inventário não grava o conteúdo aberto em disco.

- Leitor de lzip e tar em `src/shared`, em fluxo, com limites de tamanho, quantidade e expansão. Avaliar crate e licença antes de escrever um decodificador.
- Reconhecimento por conteúdo, não por nome de arquivo, em `src/subsystems/android/package`.
- Classificação em cinco grupos, com motivo por peça.
- `aether gapps inspect <zip>` em texto e JSON.

## Critérios

- [ ] Reproduz os 106 APKs, 38 com v3 válida, 62 só identificáveis e 5 sem assinatura.
- [ ] Hash do ZIP igual antes e depois. Nada do ZIP é executado nem gravado fora da área temporária.
- [x] Recusa: caminho absoluto, `..`, link, CRC errado, ZIP truncado, expansão abusiva e APK repetido com conteúdo diferente.
- [ ] Tempo, pico de memória e disco medidos neste Mac de 8 GB. Pico de memória sem crescer com o tamanho do componente.
- [x] Fixture própria pequena, sem arquivos do Google.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Implementação de 27/12/2026

- **Decodificador próprio, sem `unsafe`**, em [lzip.rs](../src/shared/codecs/lzip.rs). Alternativa avaliada: `lzma-rust2` 0.27.0 (Apache-2.0). `lzma-rs` 0.3.0 não lê lzip. O vetor de teste vem da liblzma.
- **ZIP lido do disco pelo índice**, com o mesmo validador do leitor de APK, que só mudou de lugar. A leitura é por posição e não por mapeamento: um arquivo truncado no meio dá erro, não derruba o processo.
- **Limites:** dicionário de 128 MiB, arquivo de 1 GiB, componente de 2 GiB, pacote aberto de 16 GiB e expansão de 200 vezes.
- **Memória:** 5,7 MB com arquivos pequenos e 140 MB com um arquivo de 300 MB. O pico cresce com o componente até o dicionário e para ali. Medido em crate isolado, não no ZIP real.
- **MindTheGapps e NikGapps** são reconhecidos e recusados pelo nome (AET-233).
- **Prova:** suíte `keystore` inteira, 1535 aprovados, 0 falhas, 22 ignorados (`run-20261227-214851.l4sVRbEt`).

**Falta.** ZIP real e os 106 APKs. Validar v1, v2 e v3: hoje só diz se o bloco de assinatura existe. Pacote e versão de cada APK. Quinto grupo, "fornecido pelo Aether". ZIP64 é recusado.

**Settings.** A tela fica na [AET-232](232-gapps-interface.md) e usa `Distribution`, o mesmo código da CLI.

## Risco e reversão

Decodificador é superfície de ataque: roda sobre entrada não confiável. Reversão: remover o comando.
