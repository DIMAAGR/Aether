# AET-070 — Validar fluxos de aplicativos Android reais

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

**Estado** — Condicional.

**Dependências** — [AET-045](045-expansao-apks-proprios.md), [AET-050](050-flutter-apk-release.md) e [AET-062](062-admissao-apks-terceiros.md).

## Entrega

Registros por app e por fluxo, começando por calculadora e editor open source e ampliando de acordo com os contratos disponíveis.

## Critérios de conclusão

- [x] Registrar versão, origem, hash, ABI, requisitos, contratos e perfil de segurança de cada APK.
- [ ] Comparar o fluxo escolhido com Android e registrar falhas, incompatibilidades e partes que ficaram fora da prova.
- [ ] Publicar na matriz o resultado por fluxo, incluindo a evidência de interação e o encerramento quando aplicável.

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
