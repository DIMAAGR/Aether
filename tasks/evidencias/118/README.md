# Campanha Android 15 no Mac · 16/12/2026

[Corpus e decisões de admissão](matrix.md) · [Inventário técnico](inventory.json)

## M06

Mac Apple Silicon de 8 GB, macOS 27.0, páginas de 16 KiB, Rust 1.100.1 e build release com keystore. Cada caso usa um volume previamente provisionado e um novo processo. A primeira série 217c387e58 confirmou retirada, mas falhou ao capturar as janelas. A série 32741c0967 leu o destino Metal de cada aplicação com um blit compilado apenas no teste. O primeiro e o último drawable confirmado antes de pedir fechamento têm recibo positivo. As imagens abaixo são miniaturas. Não registram o restante do desktop e não substituem a comparação de pixels com a referência. O caminho normal não aloca esses dois buffers de diagnóstico.

| APK próprio | Primeira apresentação observada | Recibos | Evidência inicial | Antes do fechamento |
|---|---:|---:|---|---|
| Hello | 13,460 s | 1 | [Hello, Android!](hello-first.png) | [inalterado](hello-close.png) |
| Counter | 21,557 s | 64 | [0](counter-first.png) | [3 após três cliques](counter-close.png) |
| Input | 20,278 s | 17 | [dois campos](input-first.png) | [Olá copiado ao segundo](input-close.png) |
| Layout, repetição 73ca35920a | 13,474 s | 26 | [linha 1](layout-first.png) | [linhas 8 a 20](layout-close.png) |

Os quatro fecharam com revogação, pausa, parada, destruição e código 0. Layout também passou em 32741c0967 sem arraste. A repetição mudou o conteúdo AppKit de 300 × 667 para 252 × 560 pontos e enviou o arraste pelas coordenadas da nova vista. O produtor manteve 1200 × 2667. A reconfiguração Android ainda não foi comprovada. Os tempos incluem observação por arquivo e compilação, com carga concorrente de inventário. Cada valor é uma amostra diagnóstica e não uma baseline de desempenho.

No par 0099cdc03d, as duas sessões terminaram com código 0, mas a primeira não recebeu o clique após a reativação. O teste recusou o par. A repetição e21c7e1a76 não obteve a primeira apresentação. O drawable foi descartado e o limite de 20 s expirou. O relógio civil do host avançou cerca de 45 minutos entre verificações. Isso não prova a causa da falha.

## Procedência e controle de acesso

O lote 0d7583e455 gerou 27 inspeções aprovadas e 31 casos bloqueados, incluindo a obtenção de dois módulos ausentes. A ausência de um artefato bloqueia a respectiva avaliação de admissão. Nos outros 27, o diagnóstico estático do doctor terminou indeterminado (7). A validação de assinaturas com SDK 36.1.0 no perfil API 35 é separada. O teste de negativa usa a mesma leitura da instalação via `install --check`, sem criar ambiente. Dezenove arquivos estão fora das fixtures próprias e oito ultrapassam o limite da CLI visual. Nenhuma execução externa foi autorizada. Faltam limites do host, isolamento entre consumidores, política de modos e validação criptográfica integrada. Não há exceção de hash para o corpus.

O AVD local contém substituições Google. A imagem default ARM64 r02 veio do [catálogo Android](https://dl.google.com/android/repository/sys-img/android/sys-img2-3.xml), com hash do ZIP conferido e SHA-256 fixados em compat_sources.py. Foram lidas as partições system, system_ext e product com debugfs em modo de leitura, incluindo os avisos de licença de cada uma. Launcher3 é a variante QuickStep. O índice v2 foi validado pelo entry.jar assinado com a [chave publicada pelo F-Droid](https://f-droid.org/en/docs/Release_Channels_and_Signing_Keys/). O inventário inclui hash, certificados e dependências declaradas. Não redistribuir os APKs. Nenhum emulador foi iniciado.

## Retomada

Executar na raiz provisionada. Os lotes geram eventos do painel, resultados e logs em target/differential/m05-suite-*. O corpus usa cache privado em target/compat e reserva 2 GiB livres. Para repetir um subconjunto, passar apenas os nomes ou IDs após compat_campaign.py. O snapshot do catálogo está fixado. Uma versão mais recente requer conferir novamente a assinatura e atualizar os hashes.

```sh
python3 tests/differential/visual_cohort.py m06-hello-ba0a56b8ac m06-counter-ba0a56b8ac m06-input-230977eed0 m06-layout-5a03477127
python3 tests/differential/visual_cohort.py --pair m06-counter-ba0a56b8ac m06-counter-06653d3d0f
python3 tests/differential/compat_campaign.py
python3 tests/differential/compat_report.py target/differential/m05-suite-0d7583e455
```
