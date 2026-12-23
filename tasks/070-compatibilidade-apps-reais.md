# AET-070 — Validar fluxos de aplicativos Android reais

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).

**Dependências** — [AET-045](045-expansao-apks-proprios.md), [AET-050](050-flutter-apk-release.md) e [AET-062](062-admissao-apks-terceiros.md).

## Entrega

Registros por app e por fluxo, começando por calculadora e editor open source e ampliando de acordo com os contratos disponíveis.

## Critérios de conclusão

- [x] Registrar versão, origem, hash, ABI, requisitos, contratos e perfil de segurança de cada APK.
- [x] Comparar o fluxo escolhido com Android e registrar falhas, incompatibilidades e partes que ficaram fora da prova.
- [x] Publicar na matriz o resultado por fluxo, incluindo a evidência de interação e o encerramento quando aplicável.

[Progressão para apps reais](../docs/engineering/aether-probe.md#apps-reais-após-os-probes)

## Inventário dos 14 apps do M07 (22/12/2026)

Análise estática por [inventory.py](evidencias/070/inventory.py), sem executar os apps, contra o índice da F-Droid de 16/12/2026. Permissões, bibliotecas, assinantes e gerenciadores do sistema citados no DEX estão em [inventory.json](evidencias/070/inventory.json).

| App | Versão | Origem | Licença | SHA-256 | SDK mín./alvo | Código nativo | Interface | A / S / R / P | Permissões |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | ---: |
| org.fossify.math | 1.4.0 (10) | F-Droid, hash e assinante conferem | GPL-3.0-only | `7c5443c22d6d…` | 26/36 | 1 arm64, 16 KiB | Compose, Kotlin | 14 / 1 / 4 / 1 | 1 |
| net.youapps.calcyou | 5.3 (11) | F-Droid, hash e assinante conferem | GPL-3.0-only | `ca9e0a308c01…` | 23/35 | 2 arm64, 16 KiB | Compose | 1 / 0 / 1 / 1 | 1 |
| com.sadellie.unitto | Titanium yellow (76) | F-Droid, hash e assinante conferem | GPL-3.0-only | `84867d992141…` | 23/36 | 2 arm64, 16 KiB | Compose, Kotlin | 5 / 7 / 9 / 2 | 7 |
| com.darkempire78.opencalculator | 3.2.0 (53) | F-Droid, hash e assinante conferem | GPL-3.0-only | `2642613868a8…` | 21/34 | nenhum | Views | 3 / 1 / 1 / 1 | 4 |
| org.solovyev.android.calculator | 2.3.3 (161) | F-Droid, hash e assinante conferem | Apache-2.0 | `b11ac8828061…` | 21/33 | nenhum | Views | 18 / 1 / 4 / 1 | 2 |
| com.ferrarid.converterpro | 4.7.0 (56) | F-Droid, hash e assinante conferem | GPL-3.0-only | `db227b14a962…` | 24/36 | 4 arm64, 16 KiB | Flutter, Kotlin | 2 / 0 / 2 / 2 | 3 |
| org.fossify.notes | 1.7.0 (13) | F-Droid, hash e assinante conferem | GPL-3.0-only | `5a56e0e39cc4…` | 26/36 | 1 arm64, 16 KiB | Compose, Kotlin | 12 / 2 / 5 / 1 | 7 |
| org.fossify.clock | 1.6.0 (10) | F-Droid, hash e assinante conferem | GPL-3.0-only | `43cf9f0ec45f…` | 26/36 | 1 arm64, 16 KiB | Compose, Kotlin | 16 / 5 / 11 / 1 | 12 |
| com.bnyro.clock | 13.0 (26) | Assinante da F-Droid, versão fora do índice | GPL-3.0-only | `0f07bfefd186…` | 23/37 | 1 arm64, 16 KiB | Compose | 6 / 5 / 11 / 1 | 11 |
| de.justquitstudios.fluttermcsweepy | 1.1.0 (4) | F-Droid, hash e assinante conferem | GPL-3.0-or-later | `c701af040deb…` | 21/35 | 2 arm64, 16 KiB | Flutter | 1 / 0 / 1 / 1 | 1 |
| net.gsantner.markor | 2026.10.0 (164) | F-Droid, hash e assinante conferem | Apache-2.0 | `c29412e02d03…` | 21/35 | nenhum | Kotlin | 11 / 2 / 3 / 2 | 7 |
| org.fossify.gallery | 1.14.3 (50) | F-Droid, hash e assinante conferem | GPL-3.0-only | `2d330eda6157…` | 26/36 | 12 arm64, 16 KiB | Compose, Kotlin | 25 / 2 / 5 / 4 | 14 |
| org.fossify.filemanager | 1.6.5 (17) | F-Droid, hash e assinante conferem | GPL-3.0-only | `ba653eade094…` | 26/36 | 1 arm64, 16 KiB | Compose, Kotlin | 16 / 1 / 2 / 2 | 7 |
| org.fossify.calendar | 1.12.2 (25) | F-Droid, hash e assinante conferem | GPL-3.0-only | `2825816d0a97…` | 26/36 | 1 arm64, 16 KiB | Compose, Kotlin | 20 / 8 / 13 / 2 | 13 |

- **A / S / R / P**: Activities, serviços, receptores e provedores do manifesto.
- **Contratos exigidos**: a lista de gerenciadores mostra o que o código cita. Citar não prova uso.
- **Perfil de segurança**: o mesmo para todos, o worker confinado do QuickCore com a admissão da [AET-062](062-admissao-apks-terceiros.md). Nenhum app tem exceção própria.
- Sem código nativo: OpenCalculator, Calculator++ e Markor. Todas as bibliotecas dos demais têm alinhamento de 16 KiB.
- Pedem todos os arquivos: Markor, Gallery e File Manager. Pedem rede: Unitto, Converter NOW e Markor.

## Campanha contra o Android de referência · 23/12/2026

[app_campaign.py](evidencias/070/app_campaign.py) roda o mesmo [roteiro](evidencias/070/roteiros) de cada app do M07 no Android 15 de referência (API 35, 16 KiB) e no Aether em QuickCore. São três rodadas intercaladas, e o lado que abre primeiro troca a cada rodada. Cada sessão parte de uma instalação nova com o mesmo armazenamento. A tela do Android foi ajustada para que a área entre as barras tenha os 1080×2400 da janela.

Uma sessão só passa com saída 0, roteiro completo, nenhuma falha fatal nos logs e nenhum processo do Aether vivo depois do fim. Resultado: **42 de 42 sessões aprovadas**, sem recusa de contrato e sem processo restante. [Registro por sessão](evidencias/070/campanha-20261223.jsonl), macOS 27.0 ARM64, commit ac63b646.

| App | Percurso | Rodadas | Diferença média por tela, mediana e máxima (0 a 255) | O que difere |
| --- | --- | --- | --- | --- |
| Clock You | cinco abas e ajustes | 3/3 | 1.5 e 7.0 | hora |
| OpenCalculator | 7+8, ajustes, rolagem, sobre | 3/3 | 11.2 e 16.2 | teclado na tela, ponto da rolagem |
| Converter NOW | comprimento, digitar 12, voltar | 3/3 | 7.0 e 10.3 | teclado na tela |
| Unitto | datas e fusos pela gaveta | 3/3 | 1.6 e 4.5 | hora |
| McSweepy | jogada e bandeira por toque longo | 3/3 | 12.6 e 106.2 | minas sorteadas |
| CalcYou | 7+8*3, resultado e gráfico | 3/3 | 0.3 e 4.1 | fase do gráfico |
| Fossify Calendar | mês, ajustes, rolagem, volta | 3/3 | 2.8 e 9.0 | ponto da rolagem |
| Fossify Clock | alarme, cronômetro, temporizador, menu | 3/3 | 0.6 e 1.4 | hora |
| File Manager | raiz, pasta, abrir texto, volta | 3/3 | 1.9 e 123.3 | seletor "Open with" ao abrir o texto |
| Gallery | pastas, fotos, foto aberta, volta | 3/3 | 7.3 e 7.3 | miniatura de vídeo (M08) |
| Fossify Calculator | conta, histórico, conversor, volta | 3/3 | 1.2 e 2.1 | antialias |
| Fossify Notes | digitar, menu, voltar a digitar | 3/3 | 6.0 e 7.2 | teclado na tela |
| Markor | introdução, novidades, documentos, abrir texto | 3/3 | 1.7 e 12.8 | altura da introdução em tela cheia |
| Calculator++ | assistente inteiro até a tela principal | 3/3 | 0.7 e 1.6 | antialias |

- **Textos, posições e cores.** Iguais nas telas comparadas a olho, um par por app. As diferenças da última coluna vêm da entrada, do relógio ou do sorteio, e não do runtime, menos a miniatura de vídeo, que é do M08.
- **Roteiros refeitos.** Na primeira série o Markor e o Calculator++ pararam na introdução, por coordenada errada do roteiro. A série deles foi repetida inteira. A primeira rodada nova dos dois passou e não está no registro, que guarda as duas seguintes.
- **Seletor.** O Android de referência tem três apps que abrem texto e pergunta qual usar. No Aether só há um, e ele abre direto.
- **Ponto da rolagem.** O `adb` manda cada trecho do arraste num salto só, e a janela do Aether manda doze passos. Com doze passos também no Android ([android_drag.py](evidencias/070/android_drag.py)), a lista desliza depois de parar 0,6 s e soltar nos dois: 187 e 232 pontos no Android, 344 no Aether. O trecho levou 0,22 a 0,27 s no Android e 0,19 s no Aether, então a velocidade também difere.
- **Repetição.** File Manager, OpenCalculator e Calendar foram repetidos em três rodadas com a build que leva as correções de 23/12. A contagem de processos restantes agora só olha quem foi iniciado pelo binário do Aether.
- **Teclado.** O Android mostra o teclado na tela e o Aether usa o do Mac. A área livre do app muda por isso.
- **Fora da prova.** Impressão, som, reprodução de vídeo, contatos e calendário do sistema, WebView e rede. Cada item tem marco no [catálogo](154-catalogo-de-compatibilidade.md).
