# AET-227 — GApps: ler e inventariar distribuições

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-073, AET-187

**Objetivo.** Reconhecer o Open GApps e mostrar tudo o que há nele, sem instalar.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** Hoje a instalação só lê um APK por vez. O ZIP usa `.tar.lz`, que o Aether não abre.

**Pedido do mantenedor em 27/12/2026.** Suportar no Aether Install a importação direta do ZIP, por seleção ou arrastando. O utilitário do macOS não extrai o pacote baixado, e o Keka extrai. Implementar em Rust, sem aplicativo externo, reconhecer a distribuição pelo conteúdo e processar cada componente sob demanda, sem descompactar tudo antes. O mesmo código atende o Install, o Settings e a CLI ([ADR 115](../docs/decisions/decisoes.md)).

**Compressão.** São duas camadas. Por fora, um ZIP. Por dentro, cada componente é um `.tar.lz`: tar comprimido com lzip, que é LZMA com cabeçalho e CRC próprios. O levantamento mediu 98 componentes. Falta confirmar no arquivo a compressão da camada externa e por que o utilitário do macOS falha: ainda é hipótese que a causa seja o lzip.

## Trabalho

- Abrir pelo índice do ZIP e ler só os componentes pedidos. O inventário não grava o conteúdo aberto em disco.

- Leitor de lzip e tar em `src/shared`, em fluxo, com limites de tamanho, quantidade e expansão. Avaliar crate e licença antes de escrever um decodificador.
- Reconhecimento por conteúdo, não por nome de arquivo, em `src/subsystems/android/package`.
- Classificação em cinco grupos, com motivo por peça.
- `aether gapps inspect <zip>` em texto e JSON.

## Critérios

- [ ] Reproduz os 106 APKs, 38 com v3 válida, 62 só identificáveis e 5 sem assinatura.
- [ ] Hash do ZIP igual antes e depois. Nada do ZIP é executado nem gravado fora da área temporária.
- [ ] Recusa: caminho absoluto, `..`, link, CRC errado, ZIP truncado, expansão abusiva e APK repetido com conteúdo diferente.
- [ ] Tempo, pico de memória e disco medidos neste Mac de 8 GB. Pico de memória sem crescer com o tamanho do componente.
- [ ] Fixture própria pequena, sem arquivos do Google.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Decodificador é superfície de ataque: roda sobre entrada não confiável. Reversão: remover o comando.
